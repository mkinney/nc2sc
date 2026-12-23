//! #63: a tool with no shape that is only in a cycle block that moves nothing (a `G84` with no
//! axis word) is an error, as it is when it moves, once per tool. Each shapeless case failed on
//! main (0f04ffe) with `verdict: PASS`. Provenance: our own programs and checks.

mod common;

use common::config;
use gcode_sim::tools::AssumedAngles;
use gcode_sim::{Config, Outcome, StockSpec};

const CONTROLS: &[&str] = &["linuxcnc", "tormach", "centroid", "fanuc", "haas", "mazak"];

/// The issue's run: no tools list, a 20 x 20 x 15 stock, a 118 degree drill angle.
fn run(program: &str, control: &str) -> Outcome {
    let cfg = Config {
        stock: StockSpec::Size([20.0, 20.0, 15.0]),
        tools: Default::default(),
        assumed: AssumedAngles {
            drill: Some(118.0),
            spot: None,
        },
        ..config(control)
    };
    gcode_sim::run(program, "cycle_no_move.nc", None, &cfg).unwrap()
}

fn unknown(o: &Outcome) -> Vec<&str> {
    (o.report.issues.iter())
        .filter(|i| i.rule == "tool-unknown")
        .map(|i| i.text.as_str())
        .collect()
}

#[test]
fn a_shapeless_tool_in_a_cycle_that_moves_nothing_is_an_error() {
    // The issue's reproduction: no comment at all.
    let program = "G21 G90 G17\nT8 M6\nG84\nG80\nM30\n";
    for control in CONTROLS {
        let o = run(program, control);
        assert!(o.report.errors > 0, "{control}: {:?}", o.report.issues);
        assert_eq!(
            unknown(&o),
            [
                "T8 has no shape (no tool table entry and no usable tool comment): its 0 moves are not simulated"
            ],
            "{control}"
        );
    }
}

#[test]
fn a_tool_with_an_unreadable_comment_in_a_cycle_that_moves_nothing_is_an_error() {
    for comment in ["(T8 something)", "(T8 M6x1)", "; T8 drill - DRILL D6"] {
        let program = format!("{comment}\nG21 G90 G17\nT8 M6\nG81 R1 F100\nG80\nM30\n");
        for control in CONTROLS {
            let o = run(&program, control);
            assert!(o.report.errors > 0, "{comment} {control}");
            assert_eq!(
                unknown(&o).len(),
                1,
                "{comment} {control}: {:?}",
                o.report.issues
            );
            assert!(
                unknown(&o)[0].starts_with("T8 has no shape"),
                "{comment} {control}"
            );
        }
    }
}

#[test]
fn a_shapeless_tool_is_reported_once_however_many_cycle_blocks() {
    let program = "G21 G90 G17\nT8 M6\nG84\nG81\nG80\nG83 R1\nG80\nT9 M6\nG84\nG80\nM30\n";
    let o = run(program, "linuxcnc");
    assert_eq!(
        unknown(&o),
        [
            "T8 has no shape (no tool table entry and no usable tool comment): its 0 moves are not simulated",
            "T9 has no shape (no tool table entry and no usable tool comment): its 0 moves are not simulated",
        ]
    );
}

#[test]
fn a_tool_with_a_shape_in_a_cycle_that_moves_nothing_still_passes() {
    // From the tools list, and from a comment that states the whole drill. On FANUC, where the
    // facts say that such a block drills nothing (#98).
    let listed = Config {
        tools: gcode_sim::tools::parse_table("units mm\n8 drill 6 angle=118\n").unwrap(),
        ..config("fanuc")
    };
    let program = "G21 G90 G17\nT8 M6\nG81\nG80\nM30\n";
    let o = gcode_sim::run(program, "cycle_no_move.nc", None, &listed).unwrap();
    assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
    let commented = format!("(T8 118deg drill - DRILL D6)\n{program}");
    let o = run(&commented, "fanuc");
    assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
}

#[test]
fn a_block_with_only_r_in_a_cycle_reports_a_shapeless_tool() {
    // FANUC drills on a block with R and no other axis word (B-64694EN-2/01 p.48), so T8 drills
    // at X0 Y0 under the G81 kept from T9: the verifier of 3e4ebe7 found it passed.
    let program = "G21 G90 G17\nT9 M6\nM3 S1000\nG0 X0. Y0. Z5.\nG81 X0. Y0. Z-5. R1. F100.\nT8 M6\nR2.\nG80\nM30\n";
    for control in CONTROLS {
        let cfg = Config {
            stock: StockSpec::Size([20.0, 20.0, 15.0]),
            tools: gcode_sim::tools::parse_table("units mm\n9 drill 6 angle=118\n").unwrap(),
            ..config(control)
        };
        let o = gcode_sim::run(program, "cycle_no_move.nc", None, &cfg).unwrap();
        // The hole is run on FANUC only (#98).
        let moves = if *control == "fanuc" { 4 } else { 0 };
        let text = format!(
            "T8 has no shape (no tool table entry and no usable tool comment): its {moves} moves are not simulated"
        );
        assert_eq!(unknown(&o), [text], "{control}");
    }
}

/// T9 has a shape and leaves its `cycle` in force; T8 runs only `block` before the G80.
fn kept_cycle(cycle: &str, block: &str, control: &str) -> Outcome {
    let program = format!(
        "(T8 drill - DRILL D6)\nG21 G90 G17\nT9 M6\nM3 S1000\nG0 X0. Y0. Z5.\n{cycle} X0. Y0. Z-5. R1. F100.\nT8 M6\n{block}\nG80\nM30\n"
    );
    let cfg = Config {
        stock: StockSpec::Size([20.0, 20.0, 15.0]),
        tools: gcode_sim::tools::parse_table("units mm\n9 drill 6 angle=118\n").unwrap(),
        assumed: AssumedAngles {
            // Under a G81 no angle is assumed, so T8 has no shape.
            drill: (cycle == "G84").then_some(118.0),
            spot: None,
        },
        ..config(control)
    };
    gcode_sim::run(&program, "cycle_no_move.nc", None, &cfg).unwrap()
}

/// The errors, and the `tool-unknown` ones, of a T8 with no shape under the G81 kept from T9.
fn under_a_kept_g81(block: &str, control: &str) -> (usize, usize) {
    let o = kept_cycle("G81", block, control);
    (o.report.errors, unknown(&o).len())
}

#[test]
fn a_home_or_machine_block_under_a_kept_cycle_does_not_run_the_cycle() {
    // The review of 7cedf0a: G28, G30 and G53 hold for their own block only, so T8 runs no cycle
    // there. The cycle stays in force for the next block; a cycle code or R in the block counts.
    for control in CONTROLS {
        for block in ["G91 G28 Z0.", "G91 G30 Z0.", "G28", "G30", "G53 Z0."] {
            // On Mazak, G28 or G30 with no axis word is an error of its own (#7).
            // FANUC refuses G28 and G30 there, LinuxCNC and PathPilot G53 (#99).
            let own = usize::from(match *control {
                "mazak" => matches!(block, "G28" | "G30"),
                "fanuc" => !block.starts_with("G53"),
                "linuxcnc" | "tormach" => block.starts_with("G53"),
                _ => false,
            });
            assert_eq!(
                under_a_kept_g81(block, control),
                (own, 0),
                "{block} {control}"
            );
        }
        for block in [
            "G91 G28 Z0.\nG90 X5. Y5.",
            "G53 Z0.\nR2.",
            "G91 G28 Z0. R2.",
            "G81 G91 G28 Z0.",
        ] {
            assert_eq!(under_a_kept_g81(block, control).1, 1, "{block} {control}");
        }
    }
}

#[test]
fn a_home_block_under_a_kept_tapping_cycle_is_not_a_tap() {
    // The same test fills the tools that tap (#54): a plain drill that only goes home under the G84
    // kept from T9 takes the assumed angle; one that also moves in the cycle does not.
    let taps = |block: &str| {
        let o = kept_cycle("G84", block, "linuxcnc");
        (o.report.issues.iter())
            .filter(|i| i.rule == "assumed-angle-tapping")
            .count()
    };
    assert_eq!(taps("G91 G28 Z0."), 0);
    assert_eq!(taps("G91 G28 Z0.\nG90 X5. Y5."), 1);
}

#[test]
fn an_r_that_belongs_to_another_code_is_not_the_r_of_the_cycle() {
    // FANUC G05.1 Q1 R_ is a level (B-64694EN-2/01 p.208), PathPilot G64 R_ a path deviation
    // (Tormach KB, G64/M59 Guide p.1). An axis word in the block still counts.
    for (block, control) in [("G05.1 Q1 R5.", "fanuc"), ("G64 P0.01 R0.01", "tormach")] {
        assert_eq!(
            under_a_kept_g81(block, control),
            (0, 0),
            "{block} {control}"
        );
        let moves = format!("{block} X5.");
        assert_eq!(under_a_kept_g81(&moves, control).1, 1, "{moves} {control}");
    }
    // On a control where the facts give G64 no R, the R counts.
    assert_eq!(under_a_kept_g81("G64 P0.01 R0.01", "linuxcnc").1, 1);
}

#[test]
fn the_x_of_a_dwell_under_a_kept_cycle_is_a_time_not_a_move() {
    // The review of 8cc146e: on FANUC and Centroid the X of G04 is the dwell time, so T8 does not
    // drill under the G81 kept from T9. Y, Z or R in the block still counts, and so does the X on
    // a control where it is not the time. Mazak is as FANUC here (H740PB0041E p.113, #7).
    let errors = under_a_kept_g81;
    for control in ["fanuc", "centroid", "mazak"] {
        for dwell in ["G04 X1.", "G04 P1000"] {
            assert_eq!(errors(dwell, control), (0, 0), "{dwell} {control}");
        }
        for block in ["G04 X1. R2.", "G04 X1. Y1.", "G04 X1. Z1.", "X1."] {
            assert_eq!(errors(block, control).1, 1, "{block} {control}");
        }
    }
    for control in ["linuxcnc", "tormach", "haas"] {
        assert_eq!(errors("G04 X1.", control).1, 1, "{control}");
    }
}

#[test]
fn a_cycle_block_that_the_mazak_check_holds_back_names_a_shapeless_tool() {
    // The check of a Mazak block (#7) takes the words out of a cycle block that it does not run, but
    // the tool is in the cycle all the same. With L0 the block only stores its data (H740PB0041E
    // p.202), so no tool drills there.
    for block in [
        "R2.",
        "Z-3.",
        "X5. K2.",
        "X5. L1.5",
        "X5. M1",
        "X5. G91 R2.",
    ] {
        assert_eq!(under_a_kept_g81(block, "mazak"), (2, 1), "{block}");
    }
    assert_eq!(under_a_kept_g81("Z-3. R2. L0", "mazak"), (0, 0));
    // A held block of T9 says nothing about T8 in the blocks after it.
    assert_eq!(
        under_a_kept_g81("T9 M6\nZ-3.\nT8 M6\nG4 X1.", "mazak"),
        (1, 0)
    );
}

#[test]
fn a_cycle_with_no_tool_loaded_is_an_error() {
    // T8 is selected, never changed in: as the moves before the first tool change (#63).
    for cycle in ["G84", "G81 R1 F100"] {
        let program = format!("G21 G90 G17\nT8\n{cycle}\nG80\nM30\n");
        for control in CONTROLS {
            let o = run(&program, control);
            assert!(o.report.errors > 0, "{cycle} {control}");
            assert_eq!(
                unknown(&o),
                ["0 moves before the first tool change are not simulated"],
                "{cycle} {control}"
            );
        }
    }
}

#[test]
fn a_shapeless_tool_that_never_enters_a_cycle_is_not_reported() {
    // Selected and changed, but no move and no cycle: nothing of it is run.
    let o = run("G21 G90 G17\nT8 M6\nM30\n", "linuxcnc");
    assert!(unknown(&o).is_empty(), "{:?}", o.report.issues);
}
