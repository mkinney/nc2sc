//! Transforms together with `--rebuild` (#75), which reads the whole arcs, with the rule for a tool
//! under a kept cycle (#63), which reads the words of a block, with cutter compensation (#1) and
//! with subprograms (#9). All programs are written by us.

use std::f64::consts::TAU;

use gcode_sim::Outcome;
use gcode_sim::rebuild::rebuild;

use super::common::{config, run};
use super::{HEAD, read, same};

/// A quarter of a circle of R6 about X5 Y8, cut to Z-2.
const ARC: &str = "G0 X5. Y2. Z5.\nG1 Z-2. F100\nG3 X11. Y8. I0. J6.\nG0 Z5.";

#[test]
fn a_whole_arc_is_where_its_chords_are() {
    for (control, start) in [
        ("fanuc", "G68 X0. Y0. R90."),
        ("haas", "G68 X3. Y-1. R30."),
        ("fanuc", "G51.1 X0."),
        ("fanuc", "G51.1 Y2."),
        ("fanuc", "G51.1 X0. Y0."),
        ("haas", "G101 X0."),
        ("haas", "G51 X2. Y0. Z0. P1.5"),
        ("centroid", "G51 X0. Y0. I-1. J1."),
        ("centroid", "G51 X1. Y0. I-0.5 J-0.5"),
    ] {
        let what = format!("{control} {start}");
        let p = read(control, &format!("{start}\n{ARC}"));
        let [a] = &p.arcs[..] else {
            panic!("{what}: {:?}", p.arcs)
        };
        let chords = &p.moves[a.moves.clone()];
        for (k, m) in chords.iter().enumerate() {
            let w = a.start + a.sweep * (k + 1) as f64 / chords.len() as f64;
            let at = [
                a.centre[0] + a.radius * w.cos(),
                a.centre[1] + a.radius * w.sin(),
            ];
            for i in 0..2 {
                assert!((at[i] - m.to[i]).abs() < 1e-9, "{what}: {at:?} {:?}", m.to);
            }
        }
        assert!((a.sweep.abs() - TAU / 4.0).abs() < 1e-9, "{what}");
    }
}

#[test]
fn a_part_with_a_transform_is_rebuilt_where_it_is_cut() {
    for (control, start) in [
        ("fanuc", "G68 X0. Y0. R90."),
        ("fanuc", "G51.1 X0."),
        ("haas", "G51 X0. Y0. Z0. P0.5"),
        ("centroid", "G51 X0. Y0. I-1. J1."),
    ] {
        let o = run(control, &format!("{HEAD}{start}\n{ARC}\nM30\n"), None);
        assert_eq!(o.report.errors, 0, "{control}: {:?}", o.report.issues);
        let r = rebuild(&o, &config(control)).unwrap();
        assert!(r.matches, "{control} {start}: {:?}", r.check);
        assert_eq!(r.floors.len(), 1, "{control} {start}");
    }
}

/// T1 has a shape and leaves its G81 in force; T8 has none and runs only `block` before the G80.
fn shapeless(control: &str, block: &str) -> usize {
    let p = format!("{HEAD}G0 X0. Y0. Z5.\nG81 X0. Y0. Z-5. R1. F100.\nT8 M6\n{block}\nG80\nM30\n");
    let o: Outcome = run(control, &p, None);
    let found = o.report.issues.iter().filter(|i| i.rule == "tool-unknown");
    found.count()
}

#[test]
fn the_words_of_a_transform_do_not_run_a_kept_cycle() {
    for (control, block) in [
        ("fanuc", "G68 X0. Y0. R90."),
        ("haas", "G68 X0. Y0. R90."),
        ("fanuc", "G51.1 X0."),
        ("fanuc", "G50.1 X0. Y0."),
        ("haas", "G101 X0."),
        ("haas", "G100 X0."),
    ] {
        assert_eq!(shapeless(control, block), 0, "{control} {block}");
        // The cycle is still in force: the next block runs it, and so does a cycle code.
        for more in [format!("{block}\nX5. Y5."), format!("G81 {block}")] {
            assert_eq!(shapeless(control, &more), 1, "{control} {more}");
        }
    }
    // G16 takes no words, so those of its block are a hole; the R of a mirror is not its own.
    assert_eq!(shapeless("fanuc", "G16 X5. Y0."), 1);
    assert_eq!(shapeless("fanuc", "G51.1 X0. R2."), 1);
    // On a control that does not run the code, nothing says whose words they are.
    assert_eq!(shapeless("linuxcnc", "G68 X0. Y0. R90."), 1);
}

/// T1 is in the tool table, so nothing but the transform stops the compensation.
#[test]
fn cutter_compensation_and_a_transform_are_an_error_in_either_order() {
    let on = "G41 D1 G1 X10. Y0. F100\nY10.\n";
    let rest = "G1 X20. Y10. F100\nY20.\nG40 X30.\nG0 Z5.\n";
    for (control, start) in [
        ("fanuc", "G68 X0. Y0. R90."),
        ("haas", "G68 X0. Y0. R90."),
        ("fanuc", "G51.1 X0."),
        ("haas", "G101 X0."),
        ("fanuc", "G16"),
        ("haas", "G51 X0. Y0. Z0. P2."),
        ("centroid", "G51 X0. Y0. I-1. J1."),
    ] {
        let comp_errors = |body: &str| {
            let text = format!("{HEAD}G0 X0. Y0. Z5.\n{body}M30\n");
            let issues = run(control, &text, None).report.issues;
            let found = issues.into_iter().filter(|i| i.rule == "cutter-comp");
            found.map(|i| i.text).collect::<Vec<_>>()
        };
        // Both of these end or start an offset in a block with no move: an error of its own on FANUC.
        let no_move = if control == "fanuc" {
            "this block has none"
        } else {
            "transform"
        };
        for (body, part) in [
            (format!("{start}\nG0 X1. Y2. Z5.\n{on}{rest}"), "transform"),
            (format!("{on}{start}\n{rest}"), "transform"),
            (format!("{on}G40\n{start}\n{rest}"), no_move),
            (format!("G41 D1 {start}\n{rest}"), no_move),
        ] {
            let found = comp_errors(&body);
            assert!(
                found.iter().any(|t| t.contains(part)),
                "{control} {body}: {found:?}"
            );
        }
        // After the lead-out the transform starts as usual.
        let found = comp_errors(&format!("{on}G40 X20.\n{start}\nG0 X1. Y2. Z5.\n"));
        assert!(found.is_empty(), "{control} {start}: {found:?}");
    }
    // A mirror cancel is no move, so it is not the one that FANUC needs with G41.
    let body =
        format!("{HEAD}G0 X0. Y0. Z5.\nG1 F100\nG41 D1 G50.1 X9.\nX10.\nY10.\nG40 X20.\nM30\n");
    let o = run("fanuc", &body, None);
    assert!(
        o.report
            .issues
            .iter()
            .any(|i| i.text.contains("this block has none"))
    );
    // Compensation that starts after the end of a transform is applied.
    let body =
        format!("{HEAD}G68 X0. Y0. R90.\nG0 X1. Y2. Z5.\nG69\nG0 X0. Y0.\n{on}G40 X20.\nM30\n");
    let o = run("fanuc", &body, None);
    assert_eq!(o.report.errors, 0, "{:?}", o.report.issues);
}

#[test]
fn a_subprogram_runs_under_the_transform_of_its_caller() {
    let sub = "M30\nO100\nG1 X20. F100\nY5.\nM99";
    same(
        "fanuc",
        &format!("G68 X0. Y0. R90.\nG0 X10. Y0. Z5.\nM98 P100\nG69\nG0 X1. Y2.\n{sub}"),
        "G0 X0. Y10. Z5.\nG1 Y20. F100\nX-5.\nG0 X1. Y2.",
        1e-9,
    );
}
