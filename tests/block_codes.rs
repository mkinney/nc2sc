//! Two codes in one block (#112, #61): the P of a work offset beside an arc, G80 beside a motion
//! code, whose limit the arc radius text names, and the axis words of Haas G174 and G184.
//! Provenance: our own hand-written programs; the control facts are named in `src/block_codes.rs`.

mod common;

use common::{rules, run};
use gcode_sim::dialect::Dialect;
use gcode_sim::interp::{Program, interpret};
use gcode_sim::issue::Severity;

const HEAD: &str = "G21 G90 G17\nT1 M6\nS1000 M3\nG0 X10. Y0. Z5.\n";

fn read(control: &str, body: &str) -> Program {
    let d = Dialect::by_name(control).unwrap();
    interpret(&format!("{HEAD}{body}\nM30\n"), &d, &Default::default())
}

fn errors(p: &Program) -> Vec<(&'static str, &str)> {
    let bad = p.issues.iter().filter(|i| i.severity == Severity::Error);
    bad.map(|i| (i.rule, i.text.as_str())).collect()
}

/// `body` has no error, and moves the tool as `plain` does.
fn same(control: &str, body: &str, plain: &str) {
    let (a, b) = (read(control, body), read(control, plain));
    assert_eq!(errors(&a), [], "{control} {body}");
    let path = |p: &Program| -> Vec<_> { p.moves.iter().map(|m| (m.kind, m.from, m.to)).collect() };
    assert!(path(&a).len() > 1, "{control} {body}");
    assert_eq!(path(&a), path(&b), "{control} {body}");
}

/// `arc` in the block of `offset`, from a place of that offset, is the arc with no offset beside it.
fn same_arc(control: &str, offset: &str, arc: &str) {
    let start = format!("{offset}\nG0 X10. Y0. Z5.");
    let plain = format!("{start}\n{arc}");
    same(control, &format!("{start}\n{offset} {arc}"), &plain);
    same(control, &format!("{start}\n{arc} {offset}"), &plain);
}

#[test]
fn the_p_of_a_work_offset_is_no_count_of_turns() {
    let arc = "G3 X-10. Y0. I-10. F100.";
    for control in ["fanuc", "mazak"] {
        same_arc(control, "G54.1 P7", arc);
        // From a place of another offset the shape is not known (#141); nothing is said of turns.
        let p = read(control, &format!("G54.1 P7 {arc}"));
        let found: Vec<_> = errors(&p).iter().map(|e| e.0).collect();
        assert_eq!(found, ["arc"], "{control}");
        // A P with no work offset in the block is still of the arc.
        let p = read(control, &format!("{arc} P7"));
        assert_eq!(errors(&p)[0].0, "arc-turns", "{control}");
    }
    same_arc("mazak", "G54.1", arc); // the check adds a P1
    same_arc("centroid", "G54 P3", arc);
    // Haas G154 has its own error, and no second one about turns.
    let p = read("haas", &format!("G154 P3 {arc}"));
    let found: Vec<_> = errors(&p).iter().map(|e| e.0).collect();
    assert_eq!(found, ["code-not-interpreted"]);
    // No fact says that the P is of G54 on FANUC; one of two P words is not explained.
    for (offset, more, expected) in [
        ("G54 P3", "", &["arc-turns"][..]),
        ("G54.1 P7", " P2", &["word-twice", "arc-turns"]),
    ] {
        let body = format!("{offset}\nG0 X10. Y0. Z5.\n{offset} {arc}{more}");
        let p = read("fanuc", &body);
        let found: Vec<_> = errors(&p).iter().map(|e| e.0).collect();
        assert_eq!(found, expected, "{body}");
    }
    // LinuxCNC counts turns with it.
    let turns = read("linuxcnc", &format!("{arc} P3"));
    assert_eq!(errors(&turns), []);
    assert!(turns.arcs[0].sweep > 12.0);
}

#[test]
fn g80_after_a_motion_code_does_not_end_it_where_the_groups_differ() {
    for control in ["fanuc", "haas", "centroid", "mazak"] {
        same(control, "G0 G80 X0. Y0.", "G80 G0 X0. Y0.");
        same(control, "G0 G80\nX0. Y0.", "G80 G0\nX0. Y0.");
        same(control, "G1 G80 X0. F100.", "G80 G1 X0. F100.");
        same(
            control,
            "G2 G80 X0. Y-10. I-10. F100.",
            "G80 G2 X0. Y-10. I-10. F100.",
        );
        // It still ends the cycle.
        let drill = "G99 G81 X0. Y0. Z-2. R1. F100.\n";
        same(
            control,
            &format!("{drill}G0 G80 X5."),
            &format!("{drill}G80\nG0 X5."),
        );
        // Alone it cancels no G0 (`shared_words.rs`); after a cycle code it leaves no motion.
        for body in ["G80\nX0.", "G0 G81 G80 X0."] {
            let p = read(control, body);
            let back = body.starts_with("G80");
            assert_eq!(errors(&p).is_empty(), back, "{control} {body}");
        }
    }
    for control in ["linuxcnc", "tormach"] {
        let p = read(control, "G0 G80 X0. Y0.");
        let found = errors(&p);
        assert_eq!(found[0].0, "no-motion-mode", "{control}");
        assert!(found[0].1.contains("G0 and G80 in one block"), "{found:?}");
    }
}

/// CNC12 mill manual p.260: G80 gives back the G0 to G3 that was in force before the cycle.
#[test]
fn g80_alone_goes_back_to_the_motion_before_the_cycle_on_centroid() {
    let drill = "G99 G81 X0 Y0 Z-2 R1 F100\n";
    for (start, motion) in [("", "G0"), ("G1 X9 F100\n", "G1")] {
        for end in ["G80\nX20", "G80 X20"] {
            same(
                "centroid",
                &format!("{start}{drill}{end}"),
                &format!("{start}{drill}G80\n{motion} X20"),
            );
        }
    }
    // An arc needs its centre again.
    let p = read(
        "centroid",
        &format!("G2 X0 Y-10 I-10 J0 F100\n{drill}G80\nX20"),
    );
    assert!(!errors(&p).is_empty());
    let p = read(
        "fanuc",
        &format!(
            "{}G80\nX20.",
            drill.replace(' ', ". ").replace("G99. G81.", "G99 G81")
        ),
    );
    assert_eq!(errors(&p).last().unwrap().0, "no-motion-mode");
}

#[test]
fn two_motion_codes_beside_g80_are_named() {
    for control in ["fanuc", "haas", "centroid"] {
        let p = read(control, "G0 G1 G80 X10. F100.");
        let found = errors(&p);
        assert!(
            found[0].1.starts_with("G0 and G1 in one block"),
            "{found:?}"
        );
    }
}

/// The order of the words does not decide if the block is refused.
#[test]
fn a_motion_code_that_cannot_be_beside_g80_is_an_error_in_either_order() {
    let hole = "X5. Y0. Z-2. R1. F100.";
    for (control, one, two, words) in [
        ("linuxcnc", "G80", "G0", "X0."),
        ("tormach", "G80", "G0", "X0."),
        ("linuxcnc", "G80", "G81", hole),
        ("tormach", "G80", "G81", hole),
        ("haas", "G80", "G81", hole),
        ("mazak", "G80", "G81", hole),
        // The control refuses the block with no axis word too.
        ("linuxcnc", "G80", "G0", ""),
        ("haas", "G80", "G81", ""),
        // Two motion codes, and a G80 at any place.
        ("fanuc", "G80 G0", "G1", "X0. F100."),
        ("fanuc", "G80 G0", "G81", hole),
        ("centroid", "G80 G0", "G1", "X0. F100."),
    ] {
        for block in [
            format!("{one} {two} {words}"),
            format!("{two} {one} {words}"),
        ] {
            let p = read(control, &block);
            let found = errors(&p);
            assert_eq!(found.len(), 1, "{control} {block}: {found:?}");
            assert_eq!(found[0].0, "no-motion-mode", "{control} {block}");
            assert!(found[0].1.contains("G80"), "{found:?}");
            // Nothing of the block is run.
            assert_eq!(p.moves.len(), read(control, "").moves.len(), "{block}");
        }
    }
    // FANUC and Centroid run the last code of a group.
    for control in ["fanuc", "centroid"] {
        same(
            control,
            &format!("G80 G99 G81 {hole}"),
            &format!("G80\nG99 G81 {hole}"),
        );
        assert!(!errors(&read(control, &format!("G81 G80 {hole}"))).is_empty());
    }
    // Mach: a warning when the G80 is first, an error when it is last.
    for control in ["mach3", "mach4"] {
        let p = read(control, "G80 G0 X0.");
        assert_eq!(errors(&p), [], "{control}");
        assert!(p.issues.iter().any(|i| i.rule == "g80-not-alone"));
        let p = read(control, "G80\nG0 X0.");
        assert!(p.issues.iter().all(|i| i.rule != "g80-not-alone"));
        assert_eq!(errors(&read(control, "G0 G80 X0."))[0].0, "no-motion-mode");
    }
}

/// Centroid CNC12 mill manual p.253, Haas 96-8210 p.441, FANUC D74F-0210-PB11/02.1 p.106 and Mazak
/// H740PB0041E p.316 give the numbers.
#[test]
fn a_p_that_is_no_number_of_a_work_offset_is_an_error() {
    let arc = "G3 X-10. Y0. I-10. F100.";
    // Its shape is known from a place of any offset, so the number is the only fault.
    let step = "G91 G3 X-20. Y0. I-10. F100.";
    for (control, code, last) in [
        ("centroid", "G54", 12),
        ("fanuc", "G54.1", 300),
        ("mazak", "G54.1", 300),
    ] {
        same_arc(control, &format!("{code} P{last}"), arc);
        same_arc(control, &format!("{code} P1"), arc);
        // The last ones are the number itself as a floating-point number.
        let (over, near) = (format!("{}", last + 1), format!("{last}.00000000000000001"));
        for p in [
            over.as_str(),
            near.as_str(),
            "1.5",
            "-1",
            "1.00000000000000001",
        ] {
            // One error, beside an arc, another move or nothing.
            for move_ in [step, "G0 X0. Y0.", ""] {
                let found = read(control, &format!("{code} P{p} {move_}"));
                let rules: Vec<_> = errors(&found).iter().map(|e| e.0).collect();
                assert_eq!(rules, ["work-offset"], "{control} {code} P{p} {move_}");
            }
        }
    }
    for control in ["centroid", "fanuc", "haas"] {
        let p = read(control, &format!("G54.1 P0 {arc}"));
        assert_eq!(errors(&p)[0].0, "work-offset", "{control}");
        // No fact names G54.1 on Centroid and Haas, so its P is no count of turns either (#101).
        let p = read(control, &format!("G54.1 P7 {arc}"));
        let found: Vec<_> = errors(&p).iter().map(|e| e.0).collect();
        let all = ["work-offset", "arc"];
        assert_eq!(found, all[usize::from(control == "fanuc")..], "{control}");
    }
    // Haas G154 is not run, so its number is looked at beside an arc only.
    let p = read("haas", &format!("G154 P100 {arc}"));
    assert!(errors(&p).iter().any(|e| e.0 == "arc-turns"));
    // The P of a dwell or a scaling is not the number.
    for body in ["G54 G4 P500", "G54 P12"] {
        assert_eq!(errors(&read("centroid", body)), [], "{body}");
    }
}

/// Haas 96-8210 p.409 and LinuxCNC p.965: G0 or G1 ends the cycle, so the next one keeps nothing.
#[test]
fn a_g0_with_no_axis_word_ends_the_cycle() {
    let hole = "G99 G81 Y5. Z-2. R1. F100.";
    for control in ["fanuc", "mach3", "mach4"] {
        let count = if control == "fanuc" { "K0" } else { "L0" };
        let store = format!("G98 G81 X20. Y0. Z-2. R1. {count} F100.");
        for end in ["G0", "G1", "G80"] {
            // The X is not taken from the K0 block; the tool may be there or not (#110).
            let p = read(control, &format!("{store}\n{end}\n{hole}"));
            let found: Vec<_> = errors(&p).iter().map(|e| e.1).collect();
            assert_eq!(found, ["hole at an XY that is not known"], "{control}");
            let p = read(control, &format!("{store}\n{end}\n{hole} X10."));
            assert_eq!(errors(&p), [], "{control}");
            assert!(p.moves.iter().any(|m| m.to == [10.0, 5.0, -2.0]));
        }
        let p = read(control, &format!("{store}\n{hole}"));
        assert!(errors(&p)[0].1.contains("repeat count of 0"), "{control}");
    }
    // Before, the second cycle took the Z and R of the first.
    for control in ["fanuc", "haas", "linuxcnc", "centroid"] {
        let p = read(control, "G98 G81 X12. Y0. Z-2. R1. F100.\nG0\nG98 G81 X5.");
        assert!(errors(&p)[0].1.contains("without Z or R"), "{control}");
    }
}

/// The axis words can come in the block after `G0 G80`.
#[test]
fn a_later_block_names_the_code_that_the_g80_ended() {
    for control in ["linuxcnc", "tormach", "mach3", "mach4"] {
        let p = read(control, "G0 G80\nX0. Y0.");
        let last = errors(&p).last().unwrap().1;
        assert!(last.starts_with("G0 and G80 in one block"), "{last}");
        // On Mach4 the G0 before a G80 alone stays (`shared_words.rs`).
        if control != "mach4" {
            let p = read(control, "G80\nX0. Y0.");
            assert!(errors(&p)[0].1.starts_with("axis words with no motion"));
        }
    }
}

#[test]
fn the_words_of_an_arc_beside_g80_are_not_lost_in_a_mirror_block() {
    let p = read("fanuc", "G2 G80 G51.1 X0. I5. J0. F100.");
    let found = errors(&p);
    assert!(
        found.iter().any(|e| e.1.contains("words of an arc")),
        "{found:?}"
    );
}

#[test]
fn the_radius_text_says_when_the_limit_is_not_the_controls_own() {
    // Mach needs both end points and the centre mode.
    let arc = "G91.1\nG3 X-10.2 Y0. I-10. J0. F100.";
    for (control, own) in [
        ("linuxcnc", true),
        ("tormach", true),
        ("mazak", false),
        ("grbl", false),
        ("grblhal", false),
        ("mach3", false),
        ("mach4", false),
    ] {
        let p = read(control, arc);
        let found = errors(&p);
        let text = found.iter().find(|e| e.0 == "arc-radius").unwrap().1;
        assert_eq!(text.contains("the control refuses the arc"), own, "{text}");
        assert_eq!(text.contains("over LinuxCNC's limits"), !own, "{text}");
    }
}

#[test]
fn a_haas_one_shot_tap_makes_no_rapid_of_its_words() {
    let start = "(T1 118deg drill - DRILL D6)\nG21 G90 G17\nT1 M6\nS500 M3\nG0 X0. Y0. Z5.\n";
    for code in ["G174", "G184"] {
        for block in [
            format!("{code} Z-5. F100."),
            format!("G0 {code} X0. Y0. Z-5. F100."),
        ] {
            let o = run("haas", &format!("{start}{block}\nX5.\nG80\nM30\n"), None);
            // Before, also `rapid-into-stock` on lines 6 and 7.
            let bad = |i: &&gcode_sim::issue::Issue| i.severity == Severity::Error;
            let found: Vec<_> = (o.report.issues.iter().filter(bad))
                .map(|i| (i.rule, i.line))
                .collect();
            assert_eq!(found, [("code-not-interpreted", 6)], "{block}");
            assert_eq!(o.report.run.rapid_into_stock, 0, "{block}");
            assert!(!o.report.pass);
        }
        // Its R is no R of the cycle in force either.
        let p = read(
            "haas",
            &format!("G99 G81 X0. Y0. Z-2. R1. F100.\n{code} R3. Z-5."),
        );
        let found: Vec<_> = errors(&p).iter().map(|e| e.0).collect();
        assert_eq!(found, ["code-not-interpreted"], "{code}");
        // Its words are no hole of a cycle in force, and the place after it is not known.
        let cycle = "G99 G81 X0. Y0. Z-2. R1. F100.\n";
        let p = read("haas", &format!("{cycle}{code} X8. Y0. Z-5.\nG80"));
        assert!(p.moves.iter().all(|m| m.to[0] != 8.0), "{code}");
        let p = read("haas", &format!("{code} X8. Y0. Z-5. F100.\nG91 G1 X1."));
        let found = errors(&p);
        assert!(
            found
                .iter()
                .any(|e| e.1.contains("incremental X from an unknown")),
            "{found:?}"
        );
    }
    // The motion before it stays (group 00 is for one block): once Z is given, X5 is a rapid again.
    let o = run(
        "haas",
        &format!("{start}G174 Z-5. F100.\nX0. Y0. Z-1.\nX5.\nM30\n"),
        None,
    );
    assert!(rules(&o).contains(&("rapid-into-stock", 8)));
}
