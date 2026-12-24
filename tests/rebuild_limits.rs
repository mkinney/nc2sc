//! The rebuild at its limits: the last, partial cell at a side of the stock (#94), an arc of many
//! turns (#95), and the work of many floor levels (#96).

mod common;

use common::config;
use gcode_sim::dexel::Stock;
use gcode_sim::rebuild::{Kind, Rebuilt, rebuild, rebuild_up_to, script};
use gcode_sim::{Config, StockSpec, tools};

const HEAD: &str = "G21 G90 G17\nT1 M6\nS8000 M3\nG0 Z5\n";

fn go(program: &str, cfg: &Config) -> Rebuilt {
    let o = gcode_sim::run(program, "t.nc", None, cfg).unwrap();
    rebuild(&o, cfg).unwrap()
}

/// A stock from zero to `x` and `y`, 5 mm high, with one tool.
fn with(tool: &str, x: f64, y: f64, resolution: f64) -> Config {
    let mut cfg = config("linuxcnc");
    cfg.tools = tools::parse_table(&format!("units mm\n1 {tool}\n")).unwrap();
    cfg.stock = StockSpec::Box(Stock {
        min: [0.0, 0.0, -5.0],
        max: [x, y, 0.0],
    });
    cfg.resolution = resolution;
    cfg
}

/// The program of the issue: a ball that cuts only past the last cell centre in the stock. Then the
/// same cut along the other axis.
#[test]
fn a_cut_only_in_the_last_partial_cell_is_not_silent() {
    for (x, y, from, to, side) in [
        (1.4, 10.0, "X4.3 Y-4", "Y15", "the +X side"),
        (10.0, 1.4, "X-4 Y4.3", "X15", "the +Y side"),
    ] {
        let cfg = with("ball 6", x, y, 1.0);
        let p = format!("{HEAD}G0 {from}\nG1 Z-1 F100\nG1 {to} Z-3\nG0 Z5\nM30\n");
        let o = gcode_sim::run(&p, "t.nc", None, &cfg).unwrap();
        let r = rebuild(&o, &cfg).unwrap();
        let said = &r.check.not_compared;
        assert_eq!(said.len(), 1, "{side}: {said:?}");
        assert!(
            said[0].contains(side) && said[0].contains("lines 7 to 7"),
            "{said:?}"
        );
        assert!(r.brief().contains("WARNING, not compared"));
        let s = script::script(&o.report, &r);
        assert!(s["note"].as_str().unwrap().contains(side));
    }
}

/// The length in the warning is not more than the side.
#[test]
fn the_named_cut_is_as_long_as_the_side() {
    let p = format!("{HEAD}G0 X4.3 Y-4\nG1 Z-4 F100\nG1 Y15\nG0 Z5\nM30\n");
    let r = go(&p, &with("ball 6", 1.4, 10.0, 1.0));
    let said = &r.check.not_compared[0];
    assert!(said.contains("and 10.00 mm long"), "{said}");
}

/// Cuts at the side that are narrower than a cell: at its near corner, at its far one, and between
/// two cells.
#[test]
fn a_short_cut_in_the_last_partial_cell_is_not_silent() {
    for (tool, from, to, across) in [
        ("flat 6", -4.0, 0.0, 4.3),
        ("flat 6", 14.0, 10.0, 4.3),
        ("flat 0.6", 5.48, 5.48, 1.4),
        ("flat 0.6", 5.0, 5.0, 1.4),
    ] {
        for (axis, side) in ["the +X side", "the +Y side"].into_iter().enumerate() {
            let at = |along: f64| match axis {
                0 => format!("X{across} Y{along}"),
                _ => format!("X{along} Y{across}"),
            };
            let [x, y] = [[1.4, 10.0], [10.0, 1.4]][axis];
            let (a, b) = (at(from), at(to));
            let p = format!("{HEAD}G0 {a}\nG1 Z-2 F100\nG1 {b}\nG0 Z5\nM30\n");
            let r = go(&p, &with(tool, x, y, 1.0));
            let said = &r.check.not_compared;
            assert_eq!(said.len(), 1, "{tool} {a} {b}: {said:?}");
            assert!(said[0].contains(side), "{said:?}");
        }
    }
}

/// Cuts in the partial cell that do not reach the side (#155): a slot along it, and a plunge. Then
/// ones that go over the side and are narrower than an eighth of a cell.
#[test]
fn a_cut_behind_the_side_or_a_very_narrow_one_is_not_silent() {
    let (slot, narrow) = ("flat 0.3", "flat 0.1");
    let mut cuts = vec![
        (slot, [10.23, 3.0], [10.23, 7.0]),
        (slot, [10.23, 5.3], [10.23, 5.3]),
    ];
    cuts.extend((0..8).map(|n| {
        let y = 5.0 + 0.03 * f64::from(n);
        (narrow, [10.6, y], [10.3, y])
    }));
    for (tool, from, to) in cuts {
        for (axis, side) in ["the +X side", "the +Y side"].into_iter().enumerate() {
            let at = |p: [f64; 2]| format!("X{:.3} Y{:.3}", p[axis], p[1 - axis]);
            let (a, b) = (at(from), at(to));
            let p = format!("{HEAD}G0 {a}\nG1 Z-2 F100\nG1 {b}\nG0 Z5\nM30\n");
            let r = go(&p, &with(tool, 10.45, 10.45, 1.0));
            let said = &r.check.not_compared;
            assert_eq!(said.len(), 1, "{tool} {a} {b}: {said:?}");
            assert!(
                said[0].contains(side) && said[0].contains("up to 2.000 mm deep"),
                "{said:?}"
            );
        }
    }
}

/// A level cut with a 6 mm flat tool along a side of a square stock, its centre at `centre`.
fn beside(axis: usize, size: f64, centre: f64) -> Rebuilt {
    let at = |along: f64| match axis {
        0 => format!("X{centre:.4} Y{along}"),
        _ => format!("X{along} Y{centre:.4}"),
    };
    let (from, to) = (at(-4.0), at(15.0));
    let p = format!("{HEAD}G0 {from}\nG1 Z-1 F100\nG1 {to}\nG0 Z5\nM30\n");
    go(&p, &with("flat 6", size, size, 0.1))
}

/// A cut over the side, one that ends near it, and one whose edge is on the side, to the rounding of
/// an inch program, or past it: nothing is left out, so nothing is said.
#[test]
fn an_ordinary_cut_at_a_stock_side_gives_no_warning() {
    for size in [10.03, 10.05, 10.1] {
        for axis in [0, 1] {
            for past in [-3.5, 1.0, 2.9987, 3.0, 3.02] {
                let r = beside(axis, size, size + past);
                assert!(r.matches, "{size} {past}: {:?}", r.check);
                let said = &r.check.not_compared;
                assert!(said.is_empty(), "{size} {past}: {said:?}");
            }
        }
    }
    // A step 0.05 mm wide gets no feature and is in no column of the check.
    let r = beside(0, 10.05, 13.0);
    assert!(r.check.not_compared[0].contains("the +X side"));
}

/// The program of the issue: 32 turns, whose 33 points are all at one place. A helix too.
#[test]
fn an_arc_of_many_turns_is_rebuilt() {
    for turns in [2, 32, 33] {
        for down in ["G1 Z-2 F100\nG3 X10 Y0", "F100\nG3 X10 Y0 Z-2"] {
            let p = format!(
                "{HEAD}G0 X10 Y0\nG0 Z0.5\n{down} I-10 J0 P{turns}\nG3 X10 Y0 I-10 J0\nG0 Z5\nM30\n"
            );
            let p = p.replace("G0 Z0.5\nF100", "G1 Z0 F100");
            let r = go(&p, &config("linuxcnc"));
            assert!(r.matches, "P{turns}: {:?}", r.check);
            assert_eq!(r.floors.len(), 1, "P{turns}: {:?}", r.floors);
        }
        // Without the last, flat turn.
        let p = format!("{HEAD}G0 X10 Y0\nG1 Z-2 F100\nG3 X10 Y0 I-10 J0 P{turns}\nG0 Z5\nM30\n");
        let r = go(&p, &config("linuxcnc"));
        assert!(r.matches && r.floors.len() == 1, "P{turns}: {:?}", r.check);
        assert_eq!(r.floors[0].islands.len(), 1);
    }
}

/// One plunge at each of `n` levels, each at its own place in the corner of the stock.
fn plunges(n: usize) -> String {
    let one = |i: usize| {
        let (x, y) = (2 * (i % 18) + 3, 2 * (i / 18) + 3);
        let z = 1.0 + i as f64 * 0.01;
        format!("G0 X{x} Y{y}\nG1 Z-{z:.3} F100\nG0 Z5\n")
    };
    format!("{HEAD}{}M30\n", (0..n).map(one).collect::<String>())
}

/// Small floors cost what they cut, not the whole grid for each level: 250,000 cells here, so 100
/// levels were 25 million cells.
#[test]
fn small_floors_do_not_cost_the_whole_grid() {
    let cfg = with("flat 1", 100.0, 100.0, 0.2);
    let o = gcode_sim::run(&plunges(100), "t.nc", None, &cfg).unwrap();
    let r = rebuild_up_to(&o, &cfg, 1_000_000).unwrap();
    assert!(r.matches, "{:?}", r.check);
    assert_eq!(r.floors.len(), 100);
    assert!(r.floors.iter().all(|f| f.kind == Kind::Bore));
}

#[test]
fn too_much_work_is_an_error_that_names_the_way_out() {
    let cfg = with("flat 1", 100.0, 100.0, 0.2);
    let o = gcode_sim::run(&plunges(100), "t.nc", None, &cfg).unwrap();
    let e = rebuild_up_to(&o, &cfg, 100_000).err().unwrap();
    assert!(
        e.contains("100000 steps") && e.contains("coarser --res"),
        "{e}"
    );
}

/// 2,500 passes from corner to corner with a tool that reaches every bucket of the index: 655 million
/// entries in one level. That is far under the limit of the steps, and it is refused before the
/// memory for it is taken.
#[test]
fn an_index_too_large_for_the_memory_is_an_error() {
    let mut cfg = with("flat 100", 1024.0, 1024.0, 32.0);
    let pass = "X1024 Y1024\nX0 Y0\n";
    let p = |n| {
        format!(
            "{HEAD}G0 X0 Y0\nG1 Z-1 F500\n{}G0 Z5\nM30\n",
            pass.repeat(n)
        )
    };
    let o = gcode_sim::run(&p(1250), "t.nc", None, &cfg).unwrap();
    let e = rebuild(&o, &cfg).err().unwrap();
    assert!(
        e.contains("500000000 entries") && e.contains("without --rebuild"),
        "{e}"
    );
    // Far over both limits, the error is still the one whose advice helps.
    let o = gcode_sim::run(&p(40_000), "t.nc", None, &cfg).unwrap();
    let e = rebuild(&o, &cfg).err().unwrap();
    assert!(e.contains("without --rebuild"), "{e}");
    // Fewer passes are rebuilt as before.
    cfg.resolution = 16.0;
    let o = gcode_sim::run(&p(5), "t.nc", None, &cfg).unwrap();
    assert_eq!(rebuild(&o, &cfg).unwrap().floors.len(), 1);
}
