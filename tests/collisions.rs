//! The shank, the holder and the fixtures (#17), with programs written by hand: a deep pocket with
//! a short and a long tool, a drill, a ramp, and paths beside, over and through a vise jaw.
//! Provenance: our own tests.

mod common;

use common::{block, config, rules};
use gcode_sim::fixture::Fixture;
use gcode_sim::issue::Severity;
use gcode_sim::{Outcome, StockSpec, run_with_fixtures, tools};

const HEAD: &str = "G21 G90 G17\nT1 M6\nS8000 M3\nG0 X0 Y0 Z30\n";

/// Runs `HEAD` and `moves` on a 60 x 60 x 30 stock (top at Z0) with one tool table line.
fn go(tool: &str, moves: &str, fixtures: &[Fixture]) -> Outcome {
    let mut cfg = config("linuxcnc");
    cfg.stock = StockSpec::Size([60.0, 60.0, 30.0]);
    cfg.resolution = 0.2;
    cfg.tools = tools::parse_table(tool).unwrap();
    run_with_fixtures(&format!("{HEAD}{moves}"), "t.nc", None, &cfg, fixtures).unwrap()
}

/// A square pocket with a 6 mm cutter, 20 x 20, `depth` deep in steps of 2 mm.
fn pocket(depth: i32) -> String {
    let mut s = String::new();
    for z in (2..=depth).step_by(2) {
        s.push_str(&format!("G0 X-7 Y-7\nG1 Z-{z} F100\n"));
        for y in [-7, -3, 1, 5, 7] {
            s.push_str(&format!("G1 X7 Y{y} F500\nG1 X-7 Y{y}\n"));
        }
        s.push_str("G1 X-7 Y-7\nG1 X7 Y-7\nG1 X7 Y7\nG1 X-7 Y7\nG1 X-7 Y-7\n");
    }
    s.push_str("G0 Z30\n");
    s
}

/// The errors, as (rule, line).
fn errors(o: &Outcome) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter();
    all.filter(|i| i.severity == Severity::Error)
        .map(|i| (i.rule, i.line))
        .collect()
}

fn text<'a>(o: &'a Outcome, rule: &str) -> &'a str {
    let found = o.report.issues.iter().find(|i| i.rule == rule);
    &found.unwrap_or_else(|| panic!("no {rule}")).text
}

#[test]
fn a_deep_pocket_needs_a_long_tool() {
    // The holder is wider than the pocket, so it hits the top once the tip is below the stick-out.
    let short = "1 flat 6 flute=12 stickout=15 holder=30x20";
    let o = go(short, &pocket(16), &[]);
    let found = errors(&o);
    assert!(!found.is_empty() && !o.report.pass);
    assert!(
        found.iter().all(|r| r.0 == "holder-into-stock"),
        "{found:?}"
    );
    assert_eq!(o.report.run.holder_into_stock, found.len());
    assert!(text(&o, "holder-into-stock").contains("1.000 mm deep"));
    let long = "1 flat 6 flute=12 stickout=20 holder=30x20";
    let o = go(long, &pocket(16), &[]);
    assert_eq!(errors(&o), [], "{:?}", o.report.issues);
    assert!(o.report.pass);
}

#[test]
fn a_holder_that_fits_the_pocket_passes_and_a_wide_step_above_it_does_not() {
    // The axis stays 3 mm from the wall: a 5 mm holder fits, the 20 mm step above it does not.
    let ok = "1 flat 6 stickout=8 holder=5x30";
    assert_eq!(errors(&go(ok, &pocket(16), &[])), []);
    let step = "1 flat 6 stickout=8 holder=5x4,20x30";
    let o = go(step, &pocket(16), &[]);
    let deepest = (o.report.issues.iter()).filter(|i| i.text.contains("4.000 mm deep"));
    assert!(deepest.count() > 0, "{:?}", o.report.issues);
}

#[test]
fn material_above_the_flutes_is_the_shank_in_stock() {
    // A slot 10 deep in one pass: with 6 mm of flute, 4 mm of material meets the shank. A shank
    // thinner than the cutter does not help: the flutes do not cut that material.
    let slot = "G0 X-40\nG0 Z-10\nG1 X40 F300\nG0 Z30\n";
    for tool in ["1 flat 6 flute=6", "1 flat 6 flute=6 shank=4"] {
        let o = go(tool, slot, &[]);
        assert_eq!(errors(&o), [("shank-into-stock", 7)], "{tool}");
        assert!(text(&o, "shank-into-stock").contains("4.000 mm above the flutes"));
        assert_eq!(o.report.run.shank_into_stock, 1);
    }
    assert_eq!(errors(&go("1 flat 6 flute=10", slot, &[])), []);
    // In steps no deeper than the flutes, a shank as wide as the cutter runs along the wall.
    let steps = "1 flat 6 flute=4";
    assert_eq!(errors(&go(steps, &pocket(16), &[])), []);
    // A shank wider than the cutter hits the wall there.
    let o = go("1 flat 6 flute=4 shank=8", &pocket(16), &[]);
    assert!(errors(&o).iter().all(|r| r.0 == "shank-into-stock"));
    assert!(!errors(&o).is_empty());
}

#[test]
fn round_walls_cut_as_chords_are_not_the_shank_in_stock() {
    let mut p = String::from("G0 X7\n");
    for z in [3, 6, 9, 12, 15] {
        // A helix down to the level, then the level circle.
        p.push_str(&format!("G3 X7 Y0 Z-{z} I-7 J0 F300\nG3 X7 Y0 I-7 J0\n"));
    }
    let p = p.replacen("G3", "G1 Z0 F100\nG3", 1);
    let up = format!("{p}G0 Z30\n");
    assert_eq!(errors(&go("1 flat 6 flute=4", &up, &[])), []);
    // The core that the circles leave is 15 mm high: 4 mm of flute cannot cut it in one pass.
    let core = format!("{p}G1 X0\nG0 Z30\n");
    let o = go("1 flat 6 flute=4", &core, &[]);
    assert_eq!(errors(&o), [("shank-into-stock", 17)]);
}

/// A 10 x 10 x 10 stock (top at Z0) with one tool.
fn small(tool: &str, moves: &str) -> Outcome {
    let mut cfg = config("linuxcnc");
    cfg.stock = StockSpec::Size([10.0; 3]);
    cfg.resolution = 0.2;
    cfg.tools = tools::parse_table(tool).unwrap();
    run_with_fixtures(&format!("{HEAD}{moves}"), "t.nc", None, &cfg, &[]).unwrap()
}

#[test]
fn a_cut_in_many_small_moves_finds_the_same_as_one_move() {
    // From X-9 to X10, `count` moves to the level.
    let cut = |z: i32, count: usize| {
        let mut s = format!("G0 Z30\nG0 X-9\nG0 Z-{z}\nF100\n");
        for k in 1..=count {
            let x = -9.0 + 19.0 * k as f64 / count as f64;
            s.push_str(&format!("G1 X{x:.4}\n"));
        }
        s
    };
    for count in [1, 7, 380, 3800] {
        // 4 mm of the material is higher than the flutes, or than a holder thinner than the cutter.
        for (tool, rule) in [
            ("1 flat 6 flute=4", "shank-into-stock"),
            ("1 flat 6 stickout=4 holder=5x30", "holder-into-stock"),
        ] {
            let o = small(tool, &cut(8, count));
            let found = o.report.issues.iter().filter(|i| i.rule == rule);
            let deepest = found.filter(|i| i.text.contains(" 4.000 mm ")).count();
            assert!(deepest > 0, "{tool}, {count} moves");
            // In two levels the flutes cut it all.
            let levels = cut(4, count) + &cut(8, count);
            assert_eq!(errors(&small(tool, &levels)), [], "{tool}, {count} moves");
        }
    }
}

#[test]
fn a_shank_below_a_hole_through_the_stock_meets_no_material() {
    let through = "G0 Z2\nG1 Z-16 F100\nG0 Z30\n";
    let o = small("1 drill 6 angle=118 flute=4", through);
    assert_eq!(errors(&o), []);
    // A wider shank meets what is left around the hole.
    let o = small("1 drill 6 angle=118 flute=4 shank=8", through);
    assert!(errors(&o).contains(&("shank-into-stock", 6)));
}

#[test]
fn a_drill_goes_deeper_than_its_flutes_but_not_its_holder() {
    // The flutes cut on the way down, so a shank as wide as the drill follows into the hole.
    let hole = "G0 Z2\nG1 Z-25 F100\nG0 Z30\n";
    let o = go("1 drill 6 angle=118 flute=20", hole, &[]);
    assert_eq!(errors(&o), []);
    let o = go("1 drill 6 angle=118 flute=20 shank=8", hole, &[]);
    // The way out of a hit starts in it, so it is a finding too.
    let both = |rule| [(rule, 6), (rule, 7)];
    assert_eq!(errors(&o), both("shank-into-stock"));
    assert!(text(&o, "shank-into-stock").contains("5.000 mm"));
    let o = go("1 drill 6 angle=118 stickout=24 holder=20x30", hole, &[]);
    assert_eq!(errors(&o), both("holder-into-stock"));
}

#[test]
fn the_holder_ahead_of_the_cutter_is_seen_before_the_cutter_clears_the_way() {
    // A narrow rib along X (3 mm, as wide as the cut): the cutter removes all that the holder
    // meets, but the holder gets there first.
    let mut cfg = config("linuxcnc");
    cfg.stock = StockSpec::Size([40.0, 3.0, 30.0]);
    cfg.tools = tools::parse_table("1 flat 6 flute=8 stickout=8 holder=30x20").unwrap();
    let p = format!("{HEAD}G0 X-40\nG0 Z-10\nG1 X40 F300\nG0 Z30\n");
    let o = run_with_fixtures(&p, "t.nc", None, &cfg, &[]).unwrap();
    assert!(rules(&o).contains(&("holder-into-stock", 7)));
}

#[test]
fn a_holder_that_comes_down_behind_the_cutter_is_seen() {
    // The cutter starts over the whole small stock and ramps down off its side: only then does the
    // holder, 15 mm wide on each side, come down on what the cutter left.
    let run = |stickout: &str| {
        let mut cfg = config("linuxcnc");
        cfg.stock = StockSpec::Box(gcode_sim::dexel::Stock {
            min: [15.0, -1.4, -30.0],
            max: [20.0, 1.4, 0.0],
        });
        let tool = format!("1 flat 6 stickout={stickout} holder=30x20");
        cfg.tools = tools::parse_table(&tool).unwrap();
        let p = format!("{HEAD}G0 X17.5\nG1 Z-1 F100\nG1 X30 Z-13.5\nG0 Z30\n");
        errors(&run_with_fixtures(&p, "t.nc", None, &cfg, &[]).unwrap())
    };
    assert!(run("6").contains(&("holder-into-stock", 7)));
    assert_eq!(run("14"), []);
}

#[test]
fn a_side_contact_of_a_few_micrometres_is_touching() {
    // Two passes along one wall, the lower one a little further in, with 4 mm of flute. The wall
    // columns are at Y3.1: the first pass leaves them, the second takes them.
    let passes = |y: f64| {
        format!(
            "G0 X-40 Y0.098\nG0 Z-4\nG1 X40 F300\nG0 Z30\nG0 X-40 Y{y}\nG0 Z-8\nG1 X40\nG0 Z30\n"
        )
    };
    let tool = "1 flat 6 flute=4";
    assert_eq!(errors(&go(tool, &passes(0.103), &[])), []);
    let o = go(tool, &passes(0.15), &[]);
    assert_eq!(errors(&o), [("shank-into-stock", 11)]);
}

#[test]
fn a_thin_shank_does_not_hide_what_the_flutes_cannot_cut() {
    // A side pass of 0.5 mm, 10 mm deep with 6 mm of flute. The 4 mm shank never touches the
    // material, but no flute cuts its upper 4 mm.
    let side = "G0 X-40 Y-32.5\nG0 Z-10\nG1 X40 F300\nG0 Z30\n";
    let o = go("1 flat 6 flute=6 shank=4", side, &[]);
    assert_eq!(errors(&o), [("shank-into-stock", 7)]);
    assert_eq!(errors(&go("1 flat 6 flute=10 shank=4", side, &[])), []);
}

#[test]
fn a_path_through_a_vise_jaw_is_an_error_and_beside_it_is_not() {
    // The jaw is against the -Y side of the stock and stands 5 mm below its top.
    let jaw = Fixture::new([-40.0, -50.0, -40.0], [40.0, -30.0, -5.0]).unwrap();
    let edge = |y: f64, z: f64| format!("G0 X-45 Y{y}\nG0 Z{z}\nG1 X45 F300\nG0 Z30\n");
    let tool = "1 flat 6";
    // Along the edge with half the cutter over the jaw: above it is fine, below its top is not.
    assert_eq!(errors(&go(tool, &edge(-30.0, -4.9), &[jaw])), []);
    let o = go(tool, &edge(-30.0, -6.0), &[jaw]);
    assert_eq!(errors(&o), [("fixture-hit", 7)]);
    assert!(text(&o, "fixture-hit").contains("the cutter goes into fixture 1, 1.000 mm"));
    assert_eq!(o.report.run.fixture_hits, 1);
    assert!(!o.report.pass);
    // 3 mm from the jaw, the cutter touches it and no more; 0.1 mm nearer is a hit.
    assert_eq!(errors(&go(tool, &edge(-27.0, -10.0), &[jaw])), []);
    let o = go(tool, &edge(-27.1, -10.0), &[jaw]);
    assert_eq!(errors(&o), [("fixture-hit", 7)]);
    // The holder reaches over the jaw where the cutter does not.
    let held = "1 flat 6 stickout=12 holder=40x30";
    let far = Fixture::new([-40.0, -50.0, -40.0], [40.0, -30.0, 20.0]).unwrap();
    let o = go(held, &edge(-15.0, -4.0), &[far]);
    let hits: Vec<_> = (o.report.issues.iter())
        .filter(|i| i.rule == "fixture-hit")
        .map(|i| (i.line, i.text.contains("the holder goes into fixture 1")))
        .collect();
    // The feed along the jaw, and the rapids down and up at its ends, 5 mm from it.
    let all = [(6, true), (7, true), (8, true)];
    assert_eq!(hits, all, "{:?}", o.report.issues);
}

#[test]
fn each_part_that_goes_into_a_fixture_is_a_finding() {
    let texts = |tool: &str, post: Fixture| {
        let o = go(tool, "G1 Z5 F100\n", &[post]);
        let hits = o.report.issues.iter().filter(|i| i.rule == "fixture-hit");
        let texts: Vec<String> = hits.map(|i| i.text.clone()).collect();
        assert_eq!(o.report.run.fixture_hits, texts.len());
        texts
    };
    let post = Fixture::new([0.0; 3], [1.0, 1.0, 20.0]).unwrap();
    let all = texts("1 flat 6 flute=4 shank=8 stickout=10 holder=16x20", post);
    assert_eq!(all.len(), 3, "{all:?}");
    for part in [
        "cutter goes into fixture 1, 15.000",
        "shank goes into fixture 1, 11.000",
        "holder goes into fixture 1, 5.000",
    ] {
        assert!(all.iter().any(|t| t.contains(part)), "{part}: {all:?}");
    }
    // A shank thinner than the cutter passes beside what the cutter hits.
    let beside = Fixture::new([2.5, -1.0, 0.0], [9.0, 1.0, 20.0]).unwrap();
    let one = texts("1 flat 6 flute=4 shank=4", beside);
    assert!(one.len() == 1 && one[0].contains("the cutter"), "{one:?}");
}

#[test]
fn a_rapid_over_a_low_clamp_and_a_long_rapid_through_a_thin_one() {
    let clamp = Fixture::new([40.0, -0.05, -10.0], [40.1, 0.05, 25.0]).unwrap();
    let to = |z: f64| format!("G0 X-900000\nG0 Z{z}\nG0 X900000\nG0 Z30\n");
    assert_eq!(errors(&go("1 flat 6", &to(26.0), &[clamp])), []);
    // 1800 m in one move, over a clamp 0.1 mm wide.
    let o = go("1 flat 6", &to(20.0), &[clamp]);
    assert_eq!(errors(&o), [("fixture-hit", 7)]);
    // The point of a ball passes over an edge that its side would hit.
    let ledge = Fixture::new([32.0, -50.0, -40.0], [60.0, 50.0, 1.0]).unwrap();
    let by = |z: f64| format!("G0 X30\nG0 Z{z}\nG0 Z30\n");
    let lift = 5.0 - (25.0f64 - 4.0).sqrt();
    assert_eq!(errors(&go("1 ball 10", &by(1.01 - lift), &[ledge])), []);
    let o = go("1 ball 10", &by(0.9 - lift), &[ledge]);
    assert!(errors(&o).contains(&("fixture-hit", 6)));
}

#[test]
fn a_machine_position_move_below_a_high_fixture_is_an_error() {
    let clamp = Fixture::new([40.0, 0.0, -10.0], [50.0, 10.0, 25.0]).unwrap();
    let p = "G0 Z10\nG53 G0 X0 Y0\n";
    assert_eq!(errors(&go("1 flat 6", p, &[])), []);
    let o = go("1 flat 6", p, &[clamp]);
    assert_eq!(errors(&o), [("low-home-move", 6)]);
    assert!(text(&o, "low-home-move").contains("fixture top"));
}

#[test]
fn a_tool_without_a_holder_is_named_once_something_is_checked() {
    let note = |o: &Outcome| {
        let notes = o.report.issues.iter();
        let mut all: Vec<_> = notes.map(|i| (i.rule, i.severity)).collect();
        all.retain(|n| n.0.ends_with("-not-checked"));
        all
    };
    let p = "G1 Z-1 F100\nG0 Z30\n";
    assert_eq!(note(&go("1 flat 6", p, &[])), []);
    let o = go("1 flat 6\n2 flat 6 flute=9", p, &[]);
    let both = [
        ("holder-not-checked", Severity::Note),
        ("shank-not-checked", Severity::Note),
    ];
    assert_eq!(note(&o), both);
    assert!(text(&o, "holder-not-checked").ends_with("for: T1"));
    let o = go("1 flat 6 flute=9 stickout=20 holder=30x9", p, &[]);
    assert_eq!(note(&o), []);
}

#[test]
fn the_body_of_a_tool_changes_nothing_that_it_cuts() {
    let model = block([-30.0, -30.0, -30.0], [30.0, 30.0, 0.0]);
    let part = |tool: &str| {
        let mut cfg = config("linuxcnc");
        cfg.stock = StockSpec::Model { xy: 0.0, top: 0.0 };
        cfg.tools = tools::parse_table(tool).unwrap();
        let p = format!("{HEAD}{}", pocket(6));
        gcode_sim::run(&p, "t.nc", Some(&model), &cfg).unwrap()
    };
    let plain = part("1 bull 6 r=1");
    let held = part("1 bull 6 r=1 flute=2 shank=9 stickout=4 holder=30x9");
    let same = plain.dexel.h.iter().zip(&held.dexel.h);
    assert!(same.into_iter().all(|(a, b)| (a - b).abs() < 1e-9));
    let v = [&plain, &held].map(|o| o.report.run.removed_mm3);
    assert!((v[0] - v[1]).abs() < 1e-6, "{v:?}");
    assert!(held.report.run.shank_into_stock > 0 && held.report.run.holder_into_stock > 0);
}

#[test]
fn the_table_reads_the_body_and_refuses_what_checks_nothing() {
    let t = tools::parse_table("units inch\n1 flat 0.25 flute=1 stickout=2 holder=1x0.5,2X1\n");
    let body = t.unwrap()[&1].body.clone();
    assert_eq!(body.flute, Some(25.4));
    assert_eq!(body.stickout, Some(50.8));
    assert_eq!(body.holder, [(25.4, 12.7), (50.8, 25.4)]);
    for bad in [
        "flute=0",
        "flute=nan",
        "flute=inf",
        "flute=-3",
        "flute=9 flute=10",
        "shank=6",
        "stickout=20",
        "holder=30x20",
        "stickout=20 holder=30",
        "stickout=20 holder=30x",
        "stickout=20 holder=30x9,",
        "stickout=20 holder=30x9 holder=30x9",
        "flute=20 stickout=10 holder=30x9",
        "flutes=9",
    ] {
        let e = tools::parse_table(&format!("1 flat 6 {bad}")).unwrap_err();
        assert!(e.contains("line 1"), "{bad}: {e}");
    }
    // The flutes reach at least over the point or the ball.
    assert!(tools::parse_table("1 ball 6 flute=2").is_err());
    assert!(tools::parse_table("1 ball 6 flute=3").is_ok());
    assert!(tools::parse_table("1 drill 6 angle=118 stickout=1 holder=9x9").is_err());
    assert!(Fixture::new([0.0; 3], [1.0, 1.0, 0.0]).is_err());
    assert!(Fixture::new([0.0; 3], [1.0, f64::NAN, 1.0]).is_err());
}
