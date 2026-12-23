//! Material above the flutes that a cutter only grazed (its outer 0.01 mm) is still there for the
//! holder and the shank of each later move, also of another tool (#17). Programs written by hand.
//! Provenance: our own tests.

mod common;

use common::config;
use gcode_sim::dexel::Stock;
use gcode_sim::issue::Severity;
use gcode_sim::{Outcome, StockSpec, run, tools};

/// The errors, as (rule, line).
fn errors(o: &Outcome) -> Vec<(&'static str, usize)> {
    let all = o.report.issues.iter();
    all.filter(|i| i.severity == Severity::Error)
        .map(|i| (i.rule, i.line))
        .collect()
}

fn go(stock: StockSpec, table: &str, program: &str) -> Outcome {
    let mut cfg = config("linuxcnc");
    cfg.stock = stock;
    cfg.resolution = 0.2;
    cfg.tools = tools::parse_table(table).unwrap();
    run(program, "t.nc", None, &cfg).unwrap()
}

/// T1 goes along the X- side of a 10 mm cube, 8 mm deep with 4 mm of flute, and reaches the first
/// columns (X-4.9) with its outer 0.005 mm only. Then `middle`, and T2 comes down there.
fn grazed_then(second: &str, middle: &str) -> Outcome {
    let program = format!(
        "G21 G90 G17\nT1 M6\nS8000 M3\nG0 X-7.895 Y-9 Z30\nG0 Z-8\nG1 Y9 F100\nG0 Z30\n{middle}\
         T2 M6\nS8000 M3\nG0 X-7.895 Y0 Z30\nG1 Z-8 F100\n"
    );
    let table = format!("1 flat 6 flute=4\n2 flat 6 flute=4 {second}\n3 flat 6 flute=12\n");
    go(StockSpec::Size([10.0; 3]), &table, &program)
}

#[test]
fn a_wider_part_of_the_next_tool_meets_what_a_grazing_pass_left() {
    for (second, rule) in [
        ("stickout=4 holder=6.1x20", "holder-into-stock"),
        ("shank=6.1", "shank-into-stock"),
    ] {
        let o = grazed_then(second, "");
        assert_eq!(errors(&o), [(rule, 11)], "{:?}", o.report.issues);
        assert!(!o.report.pass);
        let hit = o.report.issues.iter().find(|i| i.rule == rule).unwrap();
        assert!(hit.text.contains(" 4.000 mm "), "{}", hit.text);
    }
}

#[test]
fn a_wider_part_passes_where_long_flutes_cut_the_material_away() {
    let clear = "T3 M6\nS8000 M3\nG0 X-7.5 Y-9 Z30\nG0 Z-8\nG1 Y9 F100\nG0 Z30\n";
    for second in ["stickout=4 holder=6.1x20", "shank=6.1"] {
        let o = grazed_then(second, clear);
        assert_eq!(errors(&o), [], "{second}");
    }
}

#[test]
fn a_holder_that_comes_down_behind_a_grazing_cutter_is_seen() {
    // One column, at X-4.9 Y0. The cutter grazes it 6 mm deep, with the holder 2 mm above the
    // stock, and then ramps away from it: only then does the holder come down on it.
    let run = |end: f64| {
        let stock = StockSpec::Box(Stock {
            min: [-5.0, -0.1, -30.0],
            max: [-4.85, 0.05, 0.0],
        });
        let program = format!(
            "G21 G90 G17\nT1 M6\nS8000 M3\nG0 X-7.895 Y-9 Z30\nG0 Z-6\nG1 Y0 F100\nG1 X-16 Z{end}\n"
        );
        let o = go(stock, "1 flat 6 flute=4 stickout=8 holder=30x20", &program);
        errors(&o)
    };
    assert_eq!(run(-13.5), [("holder-into-stock", 7)]);
    assert_eq!(run(-7.9), []);
}

/// After T1's grazing pass, `second` goes down to Z-7 with its axis at `x`, by `code` (G0 or G1),
/// after the line `spindle`. Y0.1 is the middle of a row of columns.
fn down_after_graze(second: &str, x: f64, code: &str, spindle: &str) -> Outcome {
    let program = format!(
        "G21 G90 G17\nT1 M6\nS8000 M3\nG0 X-7.895 Y-9 Z30\nG0 Z-8\nG1 Y9 F100\nG0 Z30\n\
         T2 M6\n{spindle}\nG0 X{x} Y0.1 Z30\n{code} Z-7 F100\nG0 Z30\n"
    );
    let table = format!("1 flat 6 flute=4\n2 {second}\n");
    go(StockSpec::Size([10.0; 3]), &table, &program)
}

#[test]
fn a_rapid_that_cuts_what_a_grazing_pass_left_is_an_error() {
    // Also with a tool that has no body in the table.
    for second in ["flat 2 flute=10", "flat 2"] {
        let o = down_after_graze(second, -5.85, "G0", "S8000 M3");
        assert_eq!(errors(&o), [("rapid-into-stock", 11)], "{second}");
        assert_eq!(o.report.run.rapid_into_stock, 1);
        let all = &o.report.issues;
        let hit = all.iter().find(|i| i.rule == "rapid-into-stock").unwrap();
        // The volume is that of the material that stands there, not zero.
        assert!(hit.text.contains("up to 7.000 mm deep"), "{}", hit.text);
        assert!(!hit.text.contains("removes 0.000 mm3"), "{}", hit.text);
        // The cutter's full radius counts, as in stock that no tool touched. Further out it does
        // not reach the material.
        let o = down_after_graze(second, -5.895, "G0", "S8000 M3");
        assert_eq!(errors(&o), [("rapid-into-stock", 11)], "{second}");
        let o = down_after_graze(second, -6.0, "G0", "S8000 M3");
        assert_eq!(errors(&o), [], "{second}");
    }
}

#[test]
fn a_rapid_in_very_small_moves_into_what_a_grazing_pass_left_is_an_error() {
    let mut program = String::from(
        "G21 G90 G17\nT1 M6\nS8000 M3\nG0 X-7.895 Y-9 Z30\nG0 Z-8\nG1 Y9 F100\nG0 Z30\n\
         T2 M6\nS8000 M3\nG0 X-6 Y0 Z30\nG0 Z-7\n",
    );
    for k in 1..=40 {
        program.push_str(&format!("G0 X{:.4}\n", -6.0 + 0.004 * k as f64));
    }
    let table = "1 flat 6 flute=4\n2 flat 2 flute=10\n";
    let o = go(StockSpec::Size([10.0; 3]), table, &program);
    let found = errors(&o);
    assert!(!found.is_empty(), "{:?}", o.report.issues);
    let rapid = found.iter().all(|e| e.0 == "rapid-into-stock");
    assert!(rapid, "{found:?}");
}

#[test]
fn a_feed_that_cuts_what_a_grazing_pass_left_is_a_cut() {
    let small = "flat 2 flute=10";
    let o = down_after_graze(small, -5.85, "G1", "S8000 M3");
    assert_eq!(errors(&o), []);
    assert_eq!(o.report.run.feed_plunges, 1);
    let o = down_after_graze(small, -5.85, "G1", "M5");
    assert_eq!(errors(&o), [("cut-spindle-off", 11)]);
    // The stock showed that material as cut before, so the total does not count it again.
    let beside = down_after_graze(small, -6.0, "G1", "S8000 M3");
    let v = [&o, &beside].map(|o| o.report.run.removed_mm3);
    assert!((v[0] - v[1]).abs() < 1e-6, "{v:?}");
}

#[test]
fn a_shank_a_few_micrometres_wider_than_its_cutter_is_tested_with_its_own_radius() {
    // The first columns are 2.995 mm from the axis: a shank of 6.018 mm goes 0.014 mm past them,
    // and one of 6.008 mm goes 0.009 mm past them, which is touching.
    let program = "G21 G90 G17\nT1 M6\nS8000 M3\nG0 X-7.895 Y-9 Z30\nG0 Z-8\nG1 Y9 F100\nG0 Z30\n";
    let all = ["6", "6.008", "6.012", "6.018", "6.022"].map(|shank| {
        let table = format!("1 flat 6 flute=4 shank={shank}\n");
        let o = go(StockSpec::Size([10.0; 3]), &table, program);
        errors(&o).contains(&("shank-into-stock", 6))
    });
    assert_eq!(all, [false, false, true, true, true]);
}

/// T1 (4 mm of flute) grazes the X- side at Z-8 up to Y`y`, and then does `after`.
fn after_graze(y: f64, after: &str) -> Vec<(&'static str, usize)> {
    let program =
        format!("G21 G90 G17\nT1 M6\nS8000 M3\nG0 X-7.895 Y-9 Z30\nG0 Z-8\nG1 Y{y} F100\n{after}");
    let stock = StockSpec::Size([10.0; 3]);
    errors(&go(stock, "1 flat 6 flute=4\n", &program))
}

#[test]
fn a_rapid_whose_flutes_take_a_part_of_what_a_grazing_pass_left_is_an_error() {
    let rapid = "rapid-into-stock";
    // The pass leaves Z-4 to Z0. At Z-5 the flutes take Z-4 to Z-1 of it, at Z-4 all of it.
    for z in [-7.9, -5.0, -4.0, -0.5] {
        let found = after_graze(9.0, &format!("G0 Z{z}\nG0 Y-9\n"));
        assert_eq!(found, [(rapid, 8)], "Z{z}");
    }
    // At the same height the flutes took all that they reach, and above the stock there is none.
    for z in [-8.0, 0.0] {
        let found = after_graze(9.0, &format!("G0 Z{z}\nG0 Y-9\n"));
        assert_eq!(found, [], "Z{z}");
    }
    // What was taken is gone, and what stands above it is still there.
    let twice = "G0 Z-5\nG1 Y-9\nG0 Y9\nG0 Z-4.5\nG0 Y-9\n";
    assert_eq!(after_graze(9.0, twice), [(rapid, 11)]);
    // Deeper, the flutes cut fresh stock under it and leave the rest of it standing.
    let deeper = "G0 Z-9.5\nG1 Y-9\nG0 Y9\nG0 Z-6\nG0 Y-9\n";
    assert_eq!(after_graze(9.0, deeper), [(rapid, 11)]);
}

#[test]
fn a_rapid_straight_up_from_a_grazing_pass_is_touching() {
    // The tool stays where it is in X and Y, so it goes no further into the wall. A rapid along the
    // wall from there does.
    assert_eq!(after_graze(0.0, "G0 Z30\n"), []);
    let along = after_graze(0.0, "G0 Z-5\nG0 Y-9\n");
    assert_eq!(along, [("rapid-into-stock", 8)]);
}

#[test]
fn a_grazing_pass_over_an_empty_column_leaves_nothing_there() {
    // T1 cuts the columns away to below the stock; T2 then grazes them and goes further in.
    let run = |clear: &str| {
        let program = format!(
            "G21 G90 G17\n{clear}T2 M6\nS8000 M3\nG0 X-7.895 Y-9 Z30\nG0 Z-16\nG1 Y9 F100\n\
             G1 X-7.8\nG1 Y-9\n"
        );
        let table = "1 flat 6 flute=20\n2 flat 6 flute=4\n";
        errors(&go(StockSpec::Size([10.0; 3]), table, &program))
    };
    let clear = "T1 M6\nS8000 M3\nG0 X-7 Y-9 Z30\nG0 Z-11\nG1 Y9 F100\nG0 Z30\n";
    assert_eq!(run(clear), []);
    // Without T1's pass the material is there.
    assert_eq!(run(""), [("shank-into-stock", 8)]);
}
