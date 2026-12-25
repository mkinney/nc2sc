//! Right blocks that the checks of #166 to #173 must not refuse, and what a message says of a code
//! that a manual page names. The wrong ones are in `false_passes.rs` and `silent_blocks.rs`.
//! Provenance: our own programs; the rules and their pages are in the modules named below.

mod common;

use gcode_sim::dexel::Stock;
use gcode_sim::issue::Severity::Note;
use gcode_sim::{Config, StockSpec};

/// Lines 1 to 8. The stock is 100 x 60 mm, Z0 to Z20.
const HEAD: &str =
    "%\nO1\nG21 G90 G17 G94 G40 G49 G80\nG54\nT1 M6\nS5000 M3\nG0 G43 H1 Z45.\nG0 X0. Y0.\n";

fn cfg(control: &str) -> Config {
    Config {
        stock: StockSpec::Box(Stock {
            min: [-50.0, -30.0, 0.0],
            max: [50.0, 30.0, 20.0],
        }),
        resolution: 0.5,
        ..common::config(control)
    }
}

/// The errors and warnings (rule, line, text) of a program with these lines, the first of them line
/// 9. Not the plunge of the flat end mill, and not the warning that Mazak has on each G49.
fn found(cfg: &Config, lines: &str) -> Vec<(&'static str, usize, String)> {
    let program = format!("{HEAD}{lines}\nG0 Z45.\nM5\nM30\n%\n");
    let o = gcode_sim::run(&program, "test.nc", None, cfg).unwrap();
    let told = o.report.issues.iter().filter(|i| i.severity != Note);
    let told = told.filter(|i| !matches!(i.rule, "feed-plunge" | "length-cancel"));
    told.map(|i| (i.rule, i.line, i.text.clone())).collect()
}

fn rules(control: &str, lines: &str) -> Vec<(&'static str, usize)> {
    let all = found(&cfg(control), lines);
    all.into_iter().map(|i| (i.0, i.1)).collect()
}

// `src/m_codes.rs`.

#[test]
fn the_clamp_of_centroid_opens_and_closes() {
    for lines in ["M11\nM10", "M10\nM11", "M107", "M150"] {
        assert_eq!(rules("centroid", lines), [], "{lines}");
    }
}

#[test]
fn the_haas_codes_that_move_nothing_have_no_finding() {
    for m in ["M75", "M78", "M79", "M93 P1 Q5", "M94"] {
        assert_eq!(rules("haas", m), [], "{m}");
    }
}

/// M200 and M201 stop for the operator like M0, so the spindle may stand still after them.
#[test]
fn a_stop_with_a_message_on_centroid_is_like_m0() {
    for m in ["M0", "M200", "M201"] {
        let cut = format!("{m}\nG1 Z18. F300.");
        assert_eq!(rules("centroid", &cut), [("spindle-unsure", 10)], "{m}");
        assert_eq!(rules("centroid", &format!("{m}\nM3\nG1 Z18. F300.")), []);
    }
}

#[test]
fn the_message_says_if_a_page_names_the_code() {
    for (control, m, named) in [
        ("haas", "M95", true),
        ("centroid", "M224", true),
        ("tormach", "M44", true),
        ("mach3", "M40", true),
        ("haas", "M900", false),
        ("centroid", "M900", false),
    ] {
        let all = found(&cfg(control), m);
        assert_eq!(all.len(), 1, "{control} {m}: {all:?}");
        assert_eq!((all[0].0, all[0].1), ("code-not-interpreted", 9));
        assert_eq!(all[0].2.contains("no fact"), !named, "{}", all[0].2);
    }
    // They move an axis to its home, or a gantry.
    for m in ["M91/X", "M92/X", "M74"] {
        let all = found(&cfg("centroid"), m);
        let moves = |i: &(&str, usize, String)| i.2.contains("can move the tool");
        assert!(all.iter().any(moves), "{m}: {all:?}");
    }
}

#[test]
fn an_unknown_m_code_has_one_finding_with_the_facts_too() {
    let facts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/ncfacts");
    for (control, m, rule) in [
        ("fanuc", "M88", "code-not-interpreted"),
        ("mach3", "M19", "m-code-unsure"),
    ] {
        let mut cfg = cfg(control);
        cfg.facts_dir = Some(facts.clone());
        let all: Vec<_> = found(&cfg, m).into_iter().map(|i| (i.0, i.1)).collect();
        assert_eq!(all, [(rule, 9)], "{control} {m}");
    }
}

// `src/lost_words.rs`.

#[test]
fn the_p_of_g54_1_is_the_number_of_the_offset() {
    let block = |word: &str| format!("G0 G90 G54.1 P1 X0. Y0.{word}");
    for control in ["mazak", "tormach", "fanuc", "mach4"] {
        assert_eq!(rules(control, &block("")), [], "{control}");
    }
    // It takes no Q.
    for control in ["mazak", "tormach"] {
        let want = [("word-not-read", 9)];
        assert_eq!(rules(control, &block(" Q2.")), want, "{control}");
    }
}

#[test]
fn an_e_on_an_arc_is_not_lost_in_silence() {
    for control in ["mach4", "fanuc", "haas", "mazak", "grblhal"] {
        let lost = |lines: &str| {
            let all = rules(control, lines);
            all.contains(&("word-not-read", 10))
        };
        let arc = "G1 Z18. F300.\nG2 X6. Y0. R3. F100.";
        assert!(lost(&format!("{arc} E3")), "{control}");
        assert!(!lost(arc), "{control}");
    }
    assert_eq!(rules("haas", "G81 X5. Z10. R25. F100. E500\nG80"), []);
}

#[test]
fn the_e_of_m59_is_read_on_pathpilot_only() {
    assert_eq!(rules("tormach", "M59 E2."), []);
    let linuxcnc = rules("linuxcnc", "M59 E2.");
    assert!(linuxcnc.contains(&("word-not-read", 9)), "{linuxcnc:?}");
}

// `src/dogleg.rs`.

#[test]
fn z_goes_apart_from_x_and_y_on_centroid() {
    let up = "G0 X-58. Y0.\nG0 Z5.\nG0 X-50. Z45.";
    let down = "G0 X-50.\nG0 X-58. Z5.";
    for lines in [up, down] {
        assert_eq!(rules("centroid", lines), [], "{lines}");
    }
    // Where no page says it, the path at 45 degrees counts.
    assert_eq!(rules("mach4", up), [("rapid-dogleg", 11)]);
    // X and Y together at the higher Z: no page says if they go straight.
    let slot = "G0 X-40. Y-20.\nG1 Z15. F300.\nX0. Y0.\n";
    for (back, z) in [("G0 X-40. Y-20.", ""), ("G0 X-40. Y-20.", " Z18.")] {
        let all = found(&cfg("centroid"), &format!("{slot}{back}{z}"));
        assert_eq!(all.len(), 1, "{all:?}");
        assert_eq!((all[0].0, all[0].1), ("rapid-dogleg", 12));
        assert!(all[0].2.contains("p.241"), "{}", all[0].2);
    }
    assert_eq!(rules("centroid", &format!("{slot}G0 X-40. Y-20. Z45.")), []);
}
