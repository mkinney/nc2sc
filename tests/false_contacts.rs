//! Contacts at exactly a radius (#119): a rapid back along the tool's own slot, a retract in one or
//! two blocks after a grazing pass, and a side contact of exactly 0.01 mm. And a grid that is too
//! coarse to see a tool at all (#118). Programs written by hand. Provenance: our own tests.

mod common;

use common::config;
use gcode_sim::issue::Severity;
use gcode_sim::{Outcome, StockSpec, run, tools};

fn go(size: [f64; 3], res: f64, table: &str, program: &str) -> Outcome {
    let mut cfg = config("linuxcnc");
    cfg.stock = StockSpec::Size(size);
    cfg.resolution = res;
    cfg.tools = tools::parse_table(table).unwrap();
    run(program, "t.nc", None, &cfg).unwrap()
}

/// The errors, as (rule, line).
fn errors(o: &Outcome) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter();
    all.filter(|i| i.severity == Severity::Error)
        .map(|i| (i.rule, i.line))
        .collect()
}

const CUBE: [f64; 3] = [10.0; 3];

/// A slot along X at `y`, then `back` at rapid.
fn slot(y: f64, back: &str) -> Vec<(&'static str, usize)> {
    let program = format!(
        "G21 G90 G17\nT4 M6\nS8000 M3\nG0 X-9 Y{y:.1} Z30\nG1 Z-8 F100\nG1 X9 F100\n{back}\nG1 Z30\n"
    );
    errors(&go(CUBE, 0.2, "4 flat 6", &program))
}

#[test]
fn a_rapid_back_along_the_tools_own_slot_cuts_nothing() {
    for k in -40..=40 {
        let y = f64::from(k) / 10.0;
        assert_eq!(slot(y, "G0 X-8"), [], "Y{y}");
    }
}

#[test]
fn a_rapid_into_the_wall_of_the_slot_is_still_an_error() {
    let rapid = [("rapid-into-stock", 7)];
    // Off the slot by half a cell and more, and deeper than the slot.
    assert_eq!(slot(0.1, "G0 X-8 Y0.7"), rapid);
    assert_eq!(slot(0.0, "G0 X-8 Y0.7"), rapid);
    assert_eq!(slot(0.1, "G0 X-8 Z-8.1"), rapid);
}

#[test]
fn a_rapid_that_reaches_a_column_at_exactly_its_radius_is_an_error() {
    // The first columns are at X-4.5, 3 mm from the axis: half a cell of stock is in the way.
    for x in ["-7.5", "-7.4"] {
        let program = format!("G21 G90 G17\nT4 M6\nS8000 M3\nG0 X{x} Y0.5 Z30\nG0 Z-8\nG0 Z30\n");
        let o = go(CUBE, 1.0, "4 flat 6", &program);
        assert_eq!(errors(&o), [("rapid-into-stock", 5)], "X{x}");
    }
}

/// A slot along X at `y0` in 40 x 40 x 10 mm, `then`, and `n` passes by `code`, each `step` further
/// into the wall: the first of them is lines 8 and 9.
fn widen(tool: &str, [res, y0, step]: [f64; 3], n: usize, then: &str, code: &str) -> Outcome {
    let mut program =
        format!("G21 G90 G17\nT4 M6\nS8000 M3\nG0 X-40 Y{y0} Z30\nG1 Z-8 F100\nG1 X40\n{then}\n");
    for k in 1..=n {
        let (y, x) = (y0 + step * k as f64, if k % 2 == 1 { -40 } else { 40 });
        program += &format!("{code} Y{y:.3}\n{code} X{x}\n");
    }
    program += "G0 Z30\nM30\n";
    go([40.0, 40.0, 10.0], res, tool, &program)
}

#[test]
fn a_pass_that_takes_stock_off_a_wall_is_not_excused() {
    // Each edge is exactly on the next column, and the column before it is down already.
    let all = |rule: &'static str| (0..20).map(|k| (rule, 9 + 2 * k)).collect::<Vec<_>>();
    let o = widen("4 flat 10", [0.5, 0.25, 0.5], 20, "", "G0");
    assert_eq!(errors(&o), all("rapid-into-stock"));
    let o = widen("4 flat 10", [0.5, 0.25, 0.5], 20, "M5", "G1");
    assert_eq!(errors(&o), all("cut-spindle-off"));
}

#[test]
fn a_rapid_along_a_wall_that_stopped_short_of_its_edge_is_an_error() {
    let size = [40.0, 40.0, 10.0];
    let start =
        |y: &str| format!("G21 G90 G17\nT4 M6\nS8000 M3\nG0 X-40 Y{y} Z30\nG1 Z-8 F100\nG1 X40\n");
    let half = "G0 Y0.75\nG0 X-40\nG0 Y1.25\nG0 X40\nG0 Y1.75\nG0 X-40\nG0 Z30\nM30\n";
    let o = go(size, 0.5, "4 flat 10", &(start("0.25") + half));
    assert_eq!(errors(&o), [8, 10, 12].map(|l| ("rapid-into-stock", l)));
    // 0.08 mm at the default grid.
    let o = go(
        size,
        0.1,
        "4 flat 8.5",
        &(start("-0.08") + "G0 Y0\nG0 X-40\nG0 Z30\nM30\n"),
    );
    assert_eq!(errors(&o), [("rapid-into-stock", 8)]);
}

#[test]
fn a_wall_that_only_a_wrong_pass_reached_is_not_excused() {
    // The way out has the spindle stopped, so it is no proper cut. As before #119, the way back is
    // an error where the rounding left it a column to take. S0 stops it too (#106).
    for stop in ["M5", "S0 M3"] {
        let back = |y: f64| {
            let program = format!(
                "G21 G90 G17\nT4 M6\n{stop}\nG0 X-9 Y{y:.1} Z30\nG1 Z-8 F100\nG1 X9 F100\nG0 X-8\nG0 Z30\n"
            );
            let o = go(CUBE, 0.2, "4 flat 6", &program);
            errors(&o).contains(&("rapid-into-stock", 7))
        };
        let found = (-40..=40).filter(|&k| back(f64::from(k) / 10.0)).count();
        assert!(found > 0, "{stop}");
    }
}

/// T1 grazes the X- side up to Y0.05 and goes up by `retract`; then T2 comes down beside it.
fn retract(retract: &str, shank: &str) -> Vec<&'static str> {
    let program = format!(
        "G21 G90 G17\nT1 M6\nS8000 M3\nG0 X-7.945 Y-9 Z30\nG0 Z-8\nG1 Y0.05 F100\n{retract}\n\
         T2 M6\nS8000 M3\nG0 X-5.96 Y0.05 Z30\nG1 Z-8 F100\nG0 Z30\n"
    );
    let table = format!("1 flat 6 flute=4\n2 flat 2 flute=4 shank={shank}\n");
    let found = errors(&go(CUBE, 0.1, &table, &program));
    found.into_iter().map(|e| e.0).collect()
}

#[test]
fn a_retract_after_a_grazing_pass_is_the_same_in_one_block_and_in_two() {
    for up in ["G1 Z-4\nG1 Z30", "G1 Z30", "G0 Z-4\nG0 Z30", "G0 Z30"] {
        assert_eq!(retract(up, "2.06"), Vec::<&str>::new(), "{up}");
        // A wider shank meets what the pass left further along the wall.
        let wide = retract(up, "3");
        assert!(!wide.is_empty(), "{up}");
        assert!(
            wide.iter().all(|r| *r == "shank-into-stock"),
            "{up}: {wide:?}"
        );
    }
}

#[test]
fn a_side_contact_of_exactly_the_limit_is_touching() {
    // The first columns are at X-4.9: 2.99 mm from the axis at X-7.89, for a radius of 3 mm.
    for (x, want) in [
        ("-7.890001", vec![]),
        ("-7.89", vec![]),
        ("-7.889999", vec![("shank-into-stock", 6)]),
    ] {
        let program =
            format!("G21 G90 G17\nT1 M6\nS8000 M3\nG0 X{x} Y-9 Z30\nG0 Z-8\nG1 Y9 F100\nG0 Z30\n");
        let found = errors(&go(CUBE, 0.2, "1 flat 6 flute=4", &program));
        let shank: Vec<_> = found.into_iter().filter(|e| e.1 == 6).collect();
        assert_eq!(shank, want, "X{x}");
    }
}

/// `tool` at X0 Y0 runs `body` on a grid of `res`; the first line of the body is line 5.
fn coarse(tool: &str, res: f64, body: &str) -> Vec<(&'static str, usize)> {
    let program = format!("G21 G90 G17 G94\nT8 M6\nS500 M3\nG0 X0. Y0. Z5.\n{body}M30\n");
    errors(&go([40.0, 40.0, 10.0], res, tool, &program))
}

#[test]
fn a_tool_that_the_grid_cannot_see_is_an_error() {
    let down = "G1 Z-6. F500.\nG1 Z5.\nG1 Z-6.\nG0 Z5.\n";
    for tool in ["8 tap 6 pitch=1", "8 drill 5 angle=118", "8 flat 5"] {
        // Once for the tool, at its first move below the top.
        assert_eq!(coarse(tool, 5.0, down), [("grid-too-coarse", 5)], "{tool}");
        let rapid = down.replace("G1", "G0");
        assert_eq!(coarse(tool, 5.0, &rapid), [("grid-too-coarse", 5)]);
    }
    // A grid that shows the tool.
    assert_eq!(coarse("8 drill 5 angle=118", 2.0, down), []);
    let tap = coarse("8 tap 6 pitch=1", 4.0, "G1 Z-6. F500.\nG0 Z5.\n");
    assert!(tap.contains(&("tap-no-cycle", 5)), "{tap:?}");
}

#[test]
fn a_tool_that_the_grid_cannot_see_may_move_where_there_is_no_stock() {
    for body in [
        "G1 X10. F500.\nG1 Z0.\nG0 Z5.\n",
        // Beside the stock, and down to there from above it.
        "G0 X40.\nG1 Z-6. F500.\nG1 Y5.\nG0 Z5.\n",
        "G0 X20.\nG1 X60. Z-6. F500.\nG0 Z5.\n",
    ] {
        assert_eq!(coarse("8 flat 5", 5.0, body), [], "{body}");
    }
}

#[test]
fn a_tool_that_the_grid_cannot_see_may_pass_a_corner_of_the_stock() {
    let at = |body: &str| coarse("8 flat 5", 5.0, body);
    // The corner is at X20 Y20: 2.828 mm from X22 Y22, and 2.404 mm from X21.7 Y21.7.
    let plunge = |xy: &str| at(&format!("G0 {xy}\nG1 Z-6. F500.\nG0 Z5.\n"));
    assert_eq!(plunge("X22. Y22."), []);
    assert_eq!(plunge("X-22. Y22."), []);
    assert_eq!(plunge("X21.7 Y21.7"), [("grid-too-coarse", 6)]);
    assert_eq!(plunge("X22."), [("grid-too-coarse", 6)]);
    // Past the corner on a slant: 2.828 mm from it, and 2.121 mm.
    let slant = |far: &str| {
        at(&format!(
            "G0 X{far} Y15.\nG1 Z-6. F500.\nG1 X15. Y{far}\nG0 Z5.\n"
        ))
    };
    assert_eq!(slant("29."), []);
    assert_eq!(slant("28."), [("grid-too-coarse", 7)]);
}
