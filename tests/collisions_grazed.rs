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
