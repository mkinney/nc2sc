//! What the first real use of a bar in an A axis showed (#208): one error for all feed moves that turn
//! A, the deepest plunges in a short list, and the comparison by angle on the command line. The
//! programs are written by hand here, and the amounts are worked out by hand beside them.

mod common;

use std::process::Command;

use common::bar::{START, TOOLS, found, go, setup, text};
use gcode_sim::issue::Severity;
use gcode_sim::rotary::{Bar, Indexed};

/// The line of the first block of a body.
const FIRST: usize = 6;
const CONTROLS: [&str; 8] = [
    "haas", "linuxcnc", "tormach", "fanuc", "centroid", "grblhal", "mach3", "mach4",
];

fn run(control: &str, body: &str) -> Indexed {
    let program = format!("{START}{body}M30\n");
    go(control, &program, &setup(Bar::Round(28.0)), None)
}

#[test]
fn feed_moves_that_turn_a_are_one_error_with_their_count() {
    // The first block has its G1; the others go on in it.
    let groove = "G0 X-20. Y0.\nG0 Z15.\nG1 Z14.5 F200.\nG1 A10.\nA20.\nX-21. A30.\nX-22. A40.\n";
    for control in CONTROLS {
        let o = run(control, &format!("{groove}G0 Z30.\n"));
        assert_eq!(
            found(&o),
            [("axis-not-simulated", FIRST + 3)],
            "{control}: {:?}",
            o.report.issues
        );
        let said = text(&o, "axis-not-simulated");
        assert!(
            said.contains("4 blocks turn A in a feed move, an arc or a cycle (A10. is the first)"),
            "{said}"
        );
        assert!(!o.report.pass && o.report.errors == 1);
        // It is no turn between cuts: that count is of the G0 turns.
        assert_eq!(o.report.bar.as_ref().unwrap().turns, 1, "{control}");
        let one = run(control, "G0 X-20. Y0.\nG0 Z15.\nG1 X-21. A10. F200.\n");
        let said = text(&one, "axis-not-simulated");
        assert!(said.contains("After this block"), "{said}");
    }
}

#[test]
fn an_arc_and_a_cycle_that_turn_a_are_in_the_same_count() {
    let body = "G0 X-20. Y0.\nG0 Z15.\nG2 X-10. Y0. I5. J0. A10. F200.\n\
                G81 X-20. Y0. Z10. R15. A20. F100.\nX-10. A30.\nG80\nG0 Z30.\n";
    for control in CONTROLS {
        let o = run(control, body);
        assert_eq!(o.report.issues.len(), {
            let all = o.report.issues.iter();
            all.filter(|i| i.severity == Severity::Note).count() + found(&o).len()
        });
        let own = found(&o)
            .into_iter()
            .filter(|f| f.0 == "axis-not-simulated");
        assert_eq!(own.map(|f| f.1).collect::<Vec<_>>(), [FIRST + 2]);
        let said = text(&o, "axis-not-simulated");
        assert!(said.contains("3 blocks turn A"), "{control}: {said}");
    }
}

#[test]
fn after_a_feed_move_that_turns_a_the_next_g0_with_an_angle_is_checked_again() {
    let feed = "G0 X-20. Y0.\nG0 Z15.\nG1 X-21. A10. F200.\nG0 Z30.\n";
    // By hand: the bar's radius is 14, so Z12 is 2 mm in it.
    let o = run("haas", &format!("{feed}G0 A90.\nG0 Z12.\nG0 Z30.\n"));
    assert_eq!(
        found(&o),
        [
            ("axis-not-simulated", FIRST + 2),
            ("rapid-into-stock", FIRST + 5)
        ]
    );
    assert!(text(&o, "rapid-into-stock").ends_with("(A90)"));
    // A turn with the tool low after it is found too: the angle that it turns from is not known.
    let o = run("haas", &format!("{feed}G0 Z12.\nG0 A90.\nG0 Z30.\n"));
    assert!(found(&o).contains(&("a-turns-low", FIRST + 5)));
    assert!(text(&o, "a-turns-low").contains("from A? to A90"));
}

#[test]
fn an_a_with_no_motion_code_in_force_says_so() {
    let program = "G21 G90 G17 G54\nT1 M6\nA90.\nG0 Z30.\nM30\n";
    let o = go("linuxcnc", program, &setup(Bar::Round(28.0)), None);
    let said = text(&o, "axis-not-simulated");
    assert!(said.contains("no G0 is in force"), "{said}");
}

/// 60 starts of 0.1 mm with the ball mill at A0 and one of 5 mm at A90, the last.
fn starts() -> String {
    let mut p = String::new();
    for k in 0..60 {
        let x = -40.0 + 0.5 * f64::from(k);
        p += &format!("G0 X{x:?} Y0.\nG0 Z15.\nG1 Z13.9 F100.\nG0 Z15.\n");
    }
    p + "G0 Z30.\nG0 A90.\nG0 X-20. Y0.\nG0 Z15.\nG1 Z9. F100.\nG0 Z30.\n"
}

#[test]
fn the_deepest_plunge_is_listed_and_each_tool_has_a_line() {
    let program = format!("{START}{}M30\n", starts()).replace("T1 M6", "T3 M6");
    let o = go("haas", &program, &setup(Bar::Round(28.0)), None);
    assert_eq!((o.report.run.feed_plunges, o.report.warnings), (61, 61));
    let deep = FIRST + 60 * 4 + 4;
    let all = o.report.issues.iter().filter(|i| i.rule == "feed-plunge");
    let (listed, notes): (Vec<_>, Vec<_>) = all.partition(|i| i.severity == Severity::Warning);
    let lines: Vec<usize> = listed.iter().map(|i| i.line).collect();
    // The columns beside the tip of the ball are a hair less deep than 5 mm. The 49 first shallow ones and the deep one, by line.
    let mut want: Vec<usize> = (0..49).map(|k| FIRST + 4 * k + 2).collect();
    want.push(deep);
    assert_eq!(lines, want);
    assert!(
        listed[49].text.contains("up to 4.99") && listed[49].text.ends_with("(A90)"),
        "{}",
        listed[49].text
    );
    let notes: Vec<&str> = notes.iter().map(|i| i.text.as_str()).collect();
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(
        notes[0].contains("61 issues") && notes[0].contains("50 deepest"),
        "{notes:?}"
    );
    assert!(
        notes[1].starts_with("61 feed plunges")
            && notes[1].contains(&format!("in line {deep}: T3")),
        "{notes:?}"
    );
}

/// The brief output of a program for a square bar of 20 mm, against the bar itself as the model.
fn brief(name: &str, body: &str) -> String {
    let dir = std::env::temp_dir().join(format!("gcode-sim-use-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let model = common::box_stl([-50.0, -10.0, -10.0], [0.0, 10.0, 10.0]);
    std::fs::write(dir.join("bar.stl"), model).unwrap();
    std::fs::write(dir.join("p.nc"), format!("{START}{body}M30\n")).unwrap();
    std::fs::write(dir.join("t.txt"), TOOLS).unwrap();
    let args = "p.nc --control haas --tools t.txt --out out --model bar.stl --bar square,20 \
                --bar-x -50,0 --chuck 60,-50 --spindle-nose 50 --res 0.2 --format brief";
    let out = Command::new(env!("CARGO_BIN_EXE_gcode-sim"))
        .current_dir(&dir)
        .args(args.split_whitespace())
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn the_brief_output_has_the_comparison_by_angle_and_a_line_of_plunges_for_each_tool() {
    // A slot 2 mm deep at A90 that the model does not have; T1 then starts twice at A0, 0.5 and 1 mm.
    let slot = "G0 A90.\nG0 X-20. Y-15.\nG0 Z8.\nG1 Y15. F300.\nG0 Z30.\nG0 A0.\n";
    let start = |x: &str, z: &str| format!("G0 X{x} Y0.\nG0 Z11.\nG1 Z{z} F100.\nG0 Z30.\n");
    let text = brief(
        "slot",
        &format!("{slot}{}{}", start("-40.", "9.5"), start("-30.", "9.")),
    );
    let rows: Vec<&str> = text.lines().filter(|l| l.starts_with("  A")).collect();
    assert_eq!(rows.len(), 4, "{text}");
    for (row, begins, ends) in [
        (rows[0], "  A0 (cut): max over-cut 1.0000 mm", "OUT"),
        (rows[1], "  A90 (cut): max over-cut 2.0000 mm", "OUT"),
        (rows[2], "  A180 (not cut): ", ""),
        (rows[3], "  A270 (not cut): ", ""),
    ] {
        assert!(row.starts_with(begins), "{text}");
        assert!(row.to_uppercase().contains(ends), "{text}");
    }
    let plunges: Vec<&str> = text.lines().filter(|l| l.contains("feed-plunge")).collect();
    assert_eq!(plunges.len(), 1, "{text}");
    let deep = FIRST + 6 + 4 + 2;
    let want = format!("line {deep} Warning feed-plunge: 2 feed plunges");
    assert!(plunges[0].contains(&want), "{text}");
    assert!(plunges[0].contains("1.000 mm deep"), "{text}");
    // One plunge is said as before.
    let text = brief("one", &start("-40.", "9.5"));
    assert!(
        text.contains("feed plunge (steeper than 45 degrees) into stock: T1 removes"),
        "{text}"
    );
}

#[test]
fn the_brief_output_says_first_that_the_model_does_not_prove_the_direction() {
    let text = brief("whole", "G0 A90.\nG0 X-20. Y0.\n");
    let lines: Vec<&str> = text.lines().collect();
    let at = |rule: &str| lines.iter().position(|l| l.contains(rule)).unwrap();
    assert_eq!(
        at("Note a-direction-not-proven:"),
        at("Note a-direction:") + 1,
        "{text}"
    );
    assert_eq!(lines.last(), Some(&"verdict: PASS"), "{text}");
}
