//! A cycle block with no X, Y or Z (#98), a machine move while a cycle is in force (#99), and cycle
//! codes beside it, an R in a dwell, words given twice and one P for two codes (#104). Each bad
//! case passed on main (6f02462). Provenance: our own programs, with results known by hand; the
//! rules are those of `data/ncfacts`, with the pages in `src/cycle_block.rs` and `block_words.rs`.

mod common;

use common::{TABLE, config, h, run};
use gcode_sim::issue::Severity;
use gcode_sim::travel::Travel;
use gcode_sim::{Config, Outcome, StockSpec, tools};

const FIVE: [&str; 5] = ["linuxcnc", "tormach", "fanuc", "centroid", "haas"];
/// The head of #104, 7 lines; the first line after it is line 8.
const HEAD: &str =
    "G21 G90 G17 G40 G80 G94\nT1 M6\nG54\nS8000 M3\nG0 X10. Y0.\nG43 Z5. H1 M8\nG98\n";

fn found(o: &Outcome, severity: Severity) -> Vec<(&'static str, usize)> {
    (o.report.issues.iter())
        .filter(|i| i.severity == severity)
        .map(|i| (i.rule, i.line))
        .collect()
}

fn of(control: &str, lines: &str) -> Outcome {
    run(control, &format!("{HEAD}{lines}\nG80\nM30\n"), None)
}

fn errors(control: &str, lines: &str) -> Vec<(&'static str, usize)> {
    found(&of(control, lines), Severity::Error)
}

fn warnings(control: &str, lines: &str) -> Vec<(&'static str, usize)> {
    let mut w = found(&of(control, lines), Severity::Warning);
    w.retain(|(rule, _)| matches!(*rule, "machine-move" | "cycle-no-axis"));
    w
}

/// The program of #98: T8 comes in under the G81 kept from T9 and runs only `block`.
fn second_tool(control: &str, block: &str) -> Outcome {
    let cfg = Config {
        stock: StockSpec::Size([20.0, 20.0, 15.0]),
        tools: tools::parse_table("units mm\n8 drill 8 angle=118\n9 drill 6 angle=118\n").unwrap(),
        ..config(control)
    };
    let p = format!(
        "G21 G90 G17\nT9 M6\nM3 S1000\nG0 X0. Y0. Z5.\nG81 X0. Y0. Z-5. R1. F100.\nT8 M6\nM3 S1000\n{block}\nG80\nM30\n"
    );
    gcode_sim::run(&p, "cycle_blocks.nc", None, &cfg).unwrap()
}

#[test]
fn fanuc_drills_on_r_alone() {
    // B-64694EN-2/01 p.48. The 8 mm drill cuts where the 6 mm one did not reach.
    for block in ["R2.", "G81 R1. F100."] {
        let o = second_tool("fanuc", block);
        let used: Vec<_> = o.program.moves.iter().filter_map(|m| m.tool).collect();
        assert!(used.contains(&8), "{block}");
        assert!(
            h(&o.dexel, 3.5, 0.0) < -1.0,
            "{block}: the 8 mm hole is not cut"
        );
        assert_eq!(found(&o, Severity::Error), [], "{block}");
    }
    // K0 stores the data (p.40), and a cycle code with no axis word and no R does not drill (p.48).
    for block in ["R2. K0", "G81", "G05.1 Q1 R5."] {
        let o = second_tool("fanuc", block);
        assert!(
            !o.program.moves.iter().any(|m| m.tool == Some(8)),
            "{block}"
        );
        assert_eq!(found(&o, Severity::Error), [], "{block}");
    }
    // The facts of G84, G85 and G88 do not say it.
    assert_eq!(
        errors("fanuc", "G85 X0. Y0. R1. Z-4. F100.\nR2."),
        [("cycle-no-axis", 9)]
    );
}

#[test]
fn fanuc_taps_on_r_alone() {
    // #118: the second thread of a G74 is not lost, so its pitch is checked.
    let table = format!("{TABLE}8 tap 6 pitch=1\n");
    let cfg = Config {
        tools: tools::parse_table(&table).unwrap(),
        ..config("fanuc")
    };
    let at = |second: &str| {
        let p = format!(
            "G21 G90 G17 G94\nT4 M6\nS2000 M3\nG0 X0. Y0. Z5.\nG81 X0. Y0. Z-9. R1. F100.\nG80\nT8 M6\nS500 M4\nG0 X0. Y0. Z5.\nG74 X0. Y0. Z-6. R1. F500.\n{second}\nG80\nM30\n"
        );
        let o = gcode_sim::run(&p, "tap.nc", None, &cfg).unwrap();
        let mut e = found(&o, Severity::Error);
        e.retain(|(_, line)| *line == 11);
        e
    };
    assert_eq!(at("R2. F900."), at("X0. R2. F900."));
    assert!(!at("R2. F900.").is_empty());
}

#[test]
fn a_fanuc_g84_with_r_alone_is_an_error_and_its_words_are_kept() {
    // #118: no fact says that G84 taps there, so the block is an error. Its F holds for the next
    // hole, where the pitch of 1.8 mm is seen.
    let table = format!("{TABLE}8 tap 6 pitch=1\n");
    let cfg = Config {
        tools: tools::parse_table(&table).unwrap(),
        ..config("fanuc")
    };
    for spindle in ["S500 M3", "M29 S500"] {
        let at = |second: &str| {
            let p = format!(
                "G21 G90 G17 G94\nT4 M6\nS2000 M3\nG0 X0. Y0. Z5.\nG81 X0. Y0. Z-9. R1. F100.\nG80\nT8 M6\nG0 X0. Y0. Z5.\n{spindle}\nG84 X0. Y0. Z-6. R1. F500.\n{second}\nG80\nM30\n"
            );
            found(
                &gcode_sim::run(&p, "tap.nc", None, &cfg).unwrap(),
                Severity::Error,
            )
        };
        assert_eq!(at("X0."), [], "{spindle}");
        assert_eq!(at("R2."), [("cycle-no-axis", 11)], "{spindle}");
        assert_eq!(
            at("R2. F900.\nX0."),
            [("cycle-no-axis", 11), ("thread-pitch", 12)],
            "{spindle}"
        );
    }
}

#[test]
fn a_cycle_block_with_no_axis_is_an_error_where_the_control_does_not_surely_drill() {
    for control in ["linuxcnc", "tormach", "centroid", "haas"] {
        for block in ["R2.", "G81 R1. F100.", "G81", "G83 R1."] {
            let e = found(&second_tool(control, block), Severity::Error);
            assert_eq!(e, [("cycle-no-axis", 8)], "{control} {block}");
        }
        // Not a cycle block, or an R that is not of the cycle.
        for block in ["M8", "F200.", "G80 R2.", "G0 R2."] {
            let e = found(&second_tool(control, block), Severity::Error);
            assert!(!e.iter().any(|e| e.0 == "cycle-no-axis"), "{block}");
        }
    }
    // L0 only stores the data on Haas (96-8210 p.462).
    let o = second_tool("haas", "G81 R1. L0");
    assert_eq!(found(&o, Severity::Error), []);
}

#[test]
fn a_dwell_does_not_hide_a_cycle_block_with_no_axis() {
    // The time of the dwell is no hole position, so the rule of `G81` alone holds.
    for control in FIVE {
        for block in ["G4 P1 G81", "G81 G4 P1", "G4 P1 G83"] {
            let e = errors(control, &format!("{HOLE}\n{block}"));
            assert_eq!(e, [("cycle-no-axis", 9)], "{control} {block}");
        }
        // A dwell alone is fine, and with the axes in the block the hole has a position.
        assert_eq!(errors(control, &format!("{HOLE}\nG4 P1\nX5.")), []);
    }
    // The X is the time here, or the hole: no fact says which.
    for control in ["fanuc", "centroid"] {
        let e = errors(control, &format!("{HOLE}\nG4 X1. G81"));
        assert_eq!(e, [("cycle-no-axis", 9)], "{control}");
        assert_eq!(errors(control, &format!("{HOLE}\nG4 X1.\nX5.")), []);
    }
    for control in ["linuxcnc", "tormach", "haas"] {
        let e = errors(control, "G4 P1 G81 X0. Y0. Z-4. R1. F100.");
        assert_eq!(e, [], "{control}");
    }
}

#[test]
fn two_machine_moves_in_a_block_are_an_error() {
    // The last code hid the other one, so a G53 after an arc passed on LinuxCNC.
    let arc = "G2 X10. Y0. R10. F100.";
    for control in FIVE.into_iter().chain(["mach3", "mach4", "mazak"]) {
        for before in ["G0 X10.", "G80", HOLE, arc] {
            for home in [
                "G53 G28 Z0.",
                "G28 G53 Z0.",
                "G28 G30 Z6.",
                "G0 G53 G28 Z0.",
            ] {
                let e = errors(control, &format!("{before}\n{home}"));
                let at = e.contains(&("motion-codes", 9));
                assert!(at, "{control} {before} {home}: {e:?}");
            }
        }
        // The same code twice asks for one move only.
        let e = errors(control, "G0 G53 G53 Z0.");
        assert!(!e.iter().any(|e| e.0 == "motion-codes"), "{control}: {e:?}");
    }
}

#[test]
fn a_haas_cycle_with_z_and_no_xy_depends_on_setting_28() {
    // 96-8210 p.510. The hole is drilled, as with the preferred ON, and the report says so.
    let block = "G81 Z-4. R1. F100.\nX0.";
    assert_eq!(errors("haas", block), []);
    assert_eq!(warnings("haas", block), [("cycle-no-axis", 8)]);
    assert_eq!(warnings("haas", "G81 Z-4. R1. L0 F100.\nX0."), []);
    assert_eq!(warnings("linuxcnc", block), []);
}

#[test]
fn a_new_r_holds_for_the_next_hole() {
    // #101: the tool goes down to the new R at rapid, into the stock.
    for control in FIVE {
        let e = errors(control, "G99 G81 X5. Z-2. R1. F100.\nR-1.\nX-5.");
        assert!(e.contains(&("rapid-into-stock", 10)), "{control}: {e:?}");
    }
}

#[test]
fn a_new_r_over_the_travel_is_seen() {
    // #120: at once where the control drills on it, else at the next hole.
    for control in FIVE {
        let (offsets, lengths) = (["G54=0,0,0".to_string()], ["T1=0".to_string()]);
        let cfg = Config {
            travel: Travel::parse(Some("0,0,0,100,100,100"), &offsets, &lengths).unwrap(),
            ..config(control)
        };
        let p = "G21 G90 G17 G54\nT1 M6\nM3 S1000\nG0 X0. Y0. Z5.\nG99 G81 X1. Z1. R2. F100.\nR110.\nX2.\nG80\nM30\n";
        let o = gcode_sim::run(p, "travel.nc", None, &cfg).unwrap();
        let e = found(&o, Severity::Error);
        assert!(e.iter().any(|e| e.0 == "travel"), "{control}: {e:?}");
    }
}

const HOLE: &str = "G81 X0. Y0. Z-4. R1. F100.";

#[test]
fn a_machine_move_with_a_cycle_in_force() {
    // FANUC PS0044 (B-64697EN/01 p.412); LinuxCNC p.954 and PathPilot KB 1100MX p.13.
    for (control, homes) in [
        ("fanuc", ["G91 G28 Z0.", "G91 G30 Z0."].as_slice()),
        ("linuxcnc", &["G53 Z0."]),
        ("tormach", &["G53 Z0."]),
    ] {
        for home in homes {
            let e = errors(control, &format!("{HOLE}\n{home}"));
            assert_eq!(e, [("machine-move", 9)], "{control} {home}");
        }
    }
    // No fact for the other pairs: a warning.
    for (control, home) in [
        ("fanuc", "G53 Z0."),
        ("linuxcnc", "G91 G28 Z0."),
        ("haas", "G91 G28 Z0."),
        ("haas", "G53 Z0."),
        ("centroid", "G91 G28 Z0."),
    ] {
        let lines = format!("{HOLE}\n{home}");
        assert_eq!(errors(control, &lines), [], "{control} {home}");
        assert_eq!(
            warnings(control, &lines),
            [("machine-move", 9)],
            "{control}"
        );
    }
    // Neither G0 nor G1 is in force after an arc either.
    let arc = "G2 X-10. Y0. R10. F100.\nG53 Z0.";
    assert!(errors("linuxcnc", arc).contains(&("machine-move", 9)));
}

#[test]
fn a_machine_move_after_the_cycle_is_cancelled_is_fine() {
    for control in FIVE {
        for home in ["G91 G28 Z0.", "G53 Z0.", "G30 Z6."] {
            for before in ["G80\n", "G0\n", "G80 ", "G0 ", "G1 "] {
                let lines = format!("{HOLE}\n{before}{home}");
                assert_eq!(errors(control, &lines), [], "{control} {before}{home}");
                assert_eq!(warnings(control, &lines), [], "{control} {before}{home}");
            }
        }
    }
}

#[test]
fn a_cycle_or_an_arc_beside_a_machine_move_is_an_error() {
    // #104 case 1.
    for control in FIVE {
        for line in [
            "G53 G81 X0. Y0. Z-4. R1.",
            "G28 G81 X0. Y0. Z6. R1.",
            "G30 G83 X0. Y0. Z6. R1. Q1.",
            "G53 G2 X0. Y0. R10.",
        ] {
            let e = errors(control, line);
            assert!(e.contains(&("motion-codes", 8)), "{control} {line}: {e:?}");
        }
    }
}

#[test]
fn an_r_in_a_block_that_does_not_run_the_cycle_is_an_error() {
    // #104 case 2.
    for control in FIVE {
        for line in ["G4 P100 R2.", "G80\nG81 X0. Y0. Z-4. R1.\nG4 P100 R2."] {
            let e = errors(control, &format!("{HOLE}\n{line}\nX5."));
            let at = 8 + line.lines().count();
            assert_eq!(e, [("cycle", at)], "{control} {line}");
        }
        assert_eq!(errors(control, &format!("{HOLE}\nG4 P100\nX5.")), []);
    }
}

#[test]
fn a_word_given_twice_is_an_error_on_every_control() {
    // #104 case 4: LinuxCNC p.920, PathPilot KB 1100MX p.1, Mach3 p.116, Mach4 p.10, FANUC p.257.
    for control in FIVE.into_iter().chain(["mach3", "mach4", "mazak"]) {
        for line in [
            "G1 X0. X5. Z-1. F100.",
            "G81 X0. Y0. R1. R-1. Z-4. F100.",
            "G81 X0. Y0. R1. Z-4. L1 L0 F100.",
            "G1 X5. F100. F900.",
            "S500 S900",
            "T1 T2 M6",
        ] {
            // Mazak has an own error for the tool.
            if control == "mazak" && line.starts_with('T') {
                continue;
            }
            let e = errors(control, line);
            assert!(e.contains(&("word-twice", 8)), "{control} {line}: {e:?}");
            let times = e.iter().filter(|e| e.0 == "word-twice").count();
            assert_eq!(times, 1, "{control} {line}");
        }
        // G and M can be given more than once.
        let fine = "G0 G90 X5. M8";
        assert_eq!(errors(control, fine), [], "{control}");
    }
}

#[test]
fn one_p_for_two_codes_is_an_error() {
    // #104 case 5. The report does not name the P as a work offset.
    for control in FIVE.into_iter().chain(["mazak"]) {
        for line in ["G54.1 G4 P100", "G54.1 G30 P2 Z6."] {
            let o = of(control, line);
            let e = found(&o, Severity::Error);
            assert!(e.contains(&("work-offset", 8)), "{control} {line}: {e:?}");
        }
    }
    let o = of("fanuc", "G54.1 G4 P100");
    assert!(o.program.work_offsets.contains("G54.1"));
    assert!(!o.program.work_offsets.contains("G54.1 P100"));
    // On Mazak, G54.1 with no P is P1 (H740PB0041E p.316), and the X of a dwell is its time.
    assert_eq!(errors("mazak", "G54.1 G4 X1."), []);
    for fine in ["G54.1 P2", "G54.1 P2 X5.", "G54 G4 P100"] {
        assert_eq!(errors("fanuc", fine), [], "{fine}");
    }
}
