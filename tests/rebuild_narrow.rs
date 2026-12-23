//! The rebuild check on a stock about one cell wide: it must compare something or give an error.

mod common;

use common::config;
use gcode_sim::StockSpec;
use gcode_sim::dexel::Stock;
use gcode_sim::rebuild::rebuild;

const HEAD: &str = "G21 G90 G17\nT1 M6\nS8000 M3\nG0 Z5\n";

/// From the review of #80: in a stock half a cell wide no column has its centre inside, so there is
/// nothing to compare. That is an error, not a match.
#[test]
fn a_stock_with_no_column_centre_inside_is_an_error() {
    let mut cfg = config("linuxcnc");
    cfg.tools = gcode_sim::tools::parse_table("units mm\n1 ball 6\n").unwrap();
    for (max, ramp) in [
        ([0.05, 10.0, 0.0], "G0 X0 Y-4\nG1 Z-1 F100\nG1 Y15 Z-3"),
        ([10.0, 0.05, 0.0], "G0 X-4 Y0\nG1 Z-1 F100\nG1 X15 Z-3"),
    ] {
        cfg.stock = StockSpec::Box(Stock {
            min: [0.0, 0.0, -5.0],
            max,
        });
        cfg.resolution = 0.1;
        let p = format!("{HEAD}{ramp}\nG0 Z5\nM30\n");
        let o = gcode_sim::run(&p, "t.nc", None, &cfg).unwrap();
        assert!(o.report.run.removed_mm3 > 1.0);
        let e = rebuild(&o, &cfg).err().unwrap();
        assert!(e.contains("finer --res"), "{e}");
        // With a finer grid the ramp is compared, and it is not rebuilt.
        cfg.resolution = 0.01;
        let o = gcode_sim::run(&p, "t.nc", None, &cfg).unwrap();
        assert!(!rebuild(&o, &cfg).unwrap().matches);
    }
}

/// A 5 mm high stock whose side along `axis` is `width`; the other side is 10 mm.
fn strip(axis: usize, origin: f64, width: f64) -> StockSpec {
    let mut max = [origin + 10.0, origin + 10.0, 0.0];
    max[axis] = origin + width;
    StockSpec::Box(Stock {
        min: [origin, origin, -5.0],
        max,
    })
}

/// A cut along the strip from Z-1 to `z`, `across` from its lower side.
fn along(axis: usize, origin: f64, across: f64, z: f64) -> String {
    let at = |along: f64| {
        let mut p = [origin + along; 2];
        p[axis] = origin + across;
        format!("X{:.4} Y{:.4}", p[0], p[1])
    };
    let (from, to) = (at(-4.0), at(15.0));
    format!("{HEAD}G0 {from}\nG1 Z-1 F100\nG1 {to} Z{z}\nG0 Z5\nM30\n")
}

/// From the review of #80: in a stock from 1 to 1.05 the rounding put a column centre that is on
/// the stock side inside it. No origin and no width may give a match with nothing compared.
#[test]
fn a_narrow_stock_at_any_origin_is_never_a_false_match() {
    let mut cfg = config("linuxcnc");
    let res = cfg.resolution;
    for origin in [0.0, 0.1, 1.0, -3.7, 100.3, -1000.1] {
        for cells in [0.4, 0.5, 0.6, 1.0, 1.5] {
            for axis in [0, 1] {
                cfg.stock = strip(axis, origin, cells * res);
                // The reviewer's cut beside the first centre, a slope, and a level cut over all.
                for (tool, across, z) in [
                    ("flat 0.2", -0.08, -1.0),
                    ("ball 6", 0.0, -3.0),
                    ("flat 6", 0.0, -1.0),
                ] {
                    let case = format!("origin {origin}, {cells} cells, axis {axis}, {tool}");
                    let table = format!("units mm\n1 {tool}\n");
                    cfg.tools = gcode_sim::tools::parse_table(&table).unwrap();
                    let p = along(axis, origin, across, z);
                    let o = gcode_sim::run(&p, "t.nc", None, &cfg).unwrap();
                    match rebuild(&o, &cfg) {
                        Err(e) => assert!(cells < 1.0 && e.contains("finer --res"), "{case}: {e}"),
                        Ok(_) if cells < 1.0 => panic!("{case}: no error"),
                        Ok(r) if tool == "ball 6" => assert!(!r.matches, "{case}"),
                        Ok(r) if tool == "flat 6" => {
                            assert!(r.matches, "{case}: {:?}", r.check);
                            // One column of 100 cells, 1 mm deep.
                            assert!((r.check.simulated_mm3 - 1.0).abs() < 1e-6, "{case}");
                        }
                        // In a full cell the narrow cut is finer than the grid, a documented limit.
                        Ok(_) => {}
                    }
                }
            }
        }
    }
}
