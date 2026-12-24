//! G0 to G3 end a canned cycle: beside its code on FANUC, and with no axis word on each control
//! (#98); the texts about parameter 5162 and `,R`, and the P of G54.1 (#99, #104). Each bad case
//! passed, or had a wrong text, on 62c1d78. Provenance: our own programs, with results known by
//! hand; the rules are those of `data/ncfacts`, with the pages in `src/cycle_block.rs`.

mod common;

use common::{config, run};
use gcode_sim::issue::Severity;
use gcode_sim::{Config, Outcome, StockSpec, tools};

const FIVE: [&str; 5] = ["linuxcnc", "tormach", "fanuc", "centroid", "haas"];
const HEAD: &str =
    "G21 G90 G17 G40 G80 G94\nT1 M6\nG54\nS8000 M3\nG0 X10. Y0.\nG43 Z5. H1 M8\nG98\n";
const HOLE: &str = "G81 X0. Y0. Z-4. R1. F100.";

/// The errors of `lines` after the head; the first of them is line 8.
fn errors(control: &str, lines: &str) -> Vec<(&'static str, usize, String)> {
    found(&run(control, &format!("{HEAD}{lines}\nG80\nM30\n"), None))
}

fn found(o: &Outcome) -> Vec<(&'static str, usize, String)> {
    (o.report.issues.iter())
        .filter(|i| i.severity == Severity::Error)
        .map(|i| (i.rule, i.line, i.text.clone()))
        .collect()
}

fn at(e: &[(&'static str, usize, String)]) -> Vec<(&'static str, usize)> {
    e.iter().map(|e| (e.0, e.1)).collect()
}

/// The program of #98: T8 comes in under the G81 kept from T9 and runs `block` (line 8). The moves
/// of T8, and the errors.
fn second_tool(control: &str, block: &str) -> (usize, Vec<(&'static str, usize)>) {
    let cfg = Config {
        stock: StockSpec::Size([20.0, 20.0, 15.0]),
        tools: tools::parse_table("units mm\n8 drill 8 angle=118\n9 drill 6 angle=118\n").unwrap(),
        ..config(control)
    };
    let p = format!(
        "G21 G90 G17\nT9 M6\nM3 S1000\nG0 X0. Y0. Z5.\nG81 X0. Y0. Z-5. R1. F100.\nT8 M6\nM3 S1000\n{block}\nG80\nM30\n"
    );
    let o = gcode_sim::run(&p, "cycle_cancel.nc", None, &cfg).unwrap();
    let moves = o.program.moves.iter().filter(|m| m.tool == Some(8)).count();
    (moves, at(&found(&o)))
}

#[test]
fn a_motion_code_beside_a_cycle_cancels_it_on_fanuc() {
    // B-64694EN-2/01 p.61 for G86. In both orders no hole is drilled, and the block is an error.
    for motion in ["G0", "G1", "G2", "G3"] {
        for cycle in ["G73", "G81", "G83", "G84", "G86", "G89"] {
            for axes in ["R2.", "X5. Y0. Z-4. R1.", ""] {
                for codes in [format!("{motion} {cycle}"), format!("{cycle} {motion}")] {
                    let block = format!("{codes} {axes}");
                    let (moves, e) = second_tool("fanuc", &block);
                    assert_eq!((moves, e), (0, vec![("modal-group", 8)]), "{block}");
                }
            }
        }
    }
    // The next block is a move, not a hole at the data of the cancelled cycle.
    // As a hole it would be a second error: the Z and R are gone.
    let (_, e) = second_tool("fanuc", "G0 G86 R2.\nX5.");
    assert_eq!(e, [("modal-group", 8)]);
    // G80 beside a motion code is an ordinary block.
    assert_eq!(second_tool("fanuc", "G80 G0 X5.").1, []);
}

#[test]
fn a_motion_code_with_no_axis_drops_the_data_of_the_cycle() {
    // FANUC drills on R alone, so the second tool went to the depth of the cancelled cycle.
    for motion in ["G0", "G1", "G2", "G3", "G80", "G0 X0."] {
        let (_, e) = second_tool("fanuc", &format!("{motion}\nG81 R2."));
        assert_eq!(e, [("cycle", 9)], "{motion}");
    }
    let all = FIVE.into_iter().chain(["mach3", "mach4", "grblhal"]);
    for control in all {
        for motion in ["G0", "G1"] {
            let e = errors(control, &format!("{HOLE}\n{motion}\nG81 X5. R1."));
            assert_eq!(at(&e), [("cycle", 10)], "{control} {motion}: {e:?}");
            // With its own data the cycle runs.
            let e = errors(control, &format!("{HOLE}\n{motion}\nG81 X5. Z-4. R1."));
            assert_eq!(at(&e), [], "{control} {motion}: {e:?}");
        }
    }
}

#[test]
fn only_the_g28_error_names_parameter_5162() {
    // The fact of p.296 is of G28; the alarm of p.412 is of both.
    for (home, named) in [("G28", true), ("G30", false)] {
        let e = errors("fanuc", &format!("{HOLE}\nG91 {home} Z0."));
        assert_eq!(at(&e), [("machine-move", 9)], "{home}");
        assert!(e[0].2.contains("p.412"), "{home}: {}", e[0].2);
        assert_eq!(e[0].2.contains("5162"), named, "{home}: {}", e[0].2);
    }
}

#[test]
fn a_corner_word_is_not_called_a_word_given_twice() {
    // B-64694EN-2/01 p.92: `,R` rounds the corner after a G2 or G3. It is not simulated.
    let arc = "G1 Z-1. F100.\nG2 X0. Y-10. R10. ,R2.";
    for control in ["fanuc", "haas"] {
        let e = errors(control, arc);
        assert_eq!(at(&e), [("not-simulated", 9)], "{control}: {e:?}");
        assert!(e[0].2.contains(",R"), "{control}: {}", e[0].2);
        // Two plain words beside a comma word are still a word given twice.
        let e = errors(control, "G1 X5. X6. F100. ,R2.");
        assert!(at(&e).contains(&("word-twice", 8)), "{control}: {e:?}");
    }
}

#[test]
fn one_p_of_g54_1_beside_a_dwell_or_a_dwelling_cycle() {
    // The dwell has its time in X, so the P is of G54.1.
    let o = run("fanuc", &format!("{HEAD}G54.1 P2 G4 X1.\nM30\n"), None);
    assert_eq!(at(&found(&o)), []);
    assert!(o.program.work_offsets.contains("G54.1 P2"));
    // G76, G82, G88 and G89 dwell for their P.
    for control in ["fanuc", "haas"] {
        for cycle in ["G82", "G89"] {
            let line = format!("G54.1 {cycle} X0. Y0. Z-4. R1. P100 F100.");
            let o = run(control, &format!("{HEAD}{line}\nG80\nM30\n"), None);
            let e = at(&found(&o));
            assert_eq!(e, [("work-offset", 8)], "{control} {cycle}");
            assert!(!o.program.work_offsets.contains("G54.1 P100"), "{control}");
        }
        // G81 has no dwell. No fact names G54.1 on Haas (#101).
        let e = errors(control, "G54.1 P2 G81 X0. Y0. Z-4. R1. F100.");
        let own = [("work-offset", 8)];
        assert_eq!(at(&e), own[..usize::from(control == "haas")], "{control}");
    }
}
